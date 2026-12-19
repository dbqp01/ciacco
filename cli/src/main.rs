//! `ciacco` — operate Ciacco from a shell or an agent.
//!
//! Connects to the running app/daemon loopback API when available; falls back
//! to one-shot headless `CiaccoCore` SQLite execution for library/status/analysis
//! commands without touching audio hardware, or runs `ciacco daemon`.

mod api;
mod mcp;

use std::io::{IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::UNIX_EPOCH;

use ciacco_core::agent_api;
use ciacco_core::audio::analysis::ANALYZER_VERSION;
use ciacco_core::db::Database;
use ciacco_core::models::{SyncServerInfo, Track};
use ciacco_core::plugins::PluginTrack;
use ciacco_core::{AppPaths, AudioAnalyzer as _, CiaccoCore, CoreBootConfig, NullEventSink};
use clap::{Parser, Subcommand};
use serde_json::{json, Value};

use api::{Agent, CliError};

#[derive(Parser)]
#[command(
    name = "ciacco",
    version,
    about = "Opera Ciacco (reproductor de música) desde la terminal",
    long_about = "CLI sobre Ciacco: usa la API loopback si está corriendo, ejecuta consultas \
                  y tareas de biblioteca directamente contra SQLite sin audio en modo one-shot, \
                  o lanza la app oculta en la bandeja (--tray) para reproducción."
)]
struct Cli {
    /// Salida JSON para agentes/scripts
    #[arg(long, global = true)]
    json: bool,
    /// Ruta alternativa a agent.json
    #[arg(long, global = true, value_name = "PATH")]
    agent: Option<PathBuf>,
    /// Directorio alternativo de datos de la app (ciacco-v5.db, ajustes, agent.json)
    #[arg(long, global = true, value_name = "PATH")]
    app_data: Option<PathBuf>,
    /// No lanzar la app si no está corriendo
    #[arg(long, global = true)]
    no_launch: bool,
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Estado de la app: versión, biblioteca, reproducción y trabajos
    Status,
    /// Biblioteca: búsqueda, detalle, playlists e indexado
    Library {
        #[command(subcommand)]
        command: LibraryCommand,
    },
    /// Reproducir una pista por id
    Play {
        track_id: i64,
        /// Posición inicial en segundos
        #[arg(long)]
        position: Option<f64>,
    },
    /// Estado de reproducción completo (snapshot del player)
    Playback,
    /// Análisis guardado de una pista: mood, BPM, tonalidad y embedding CLAP
    Analysis { track_id: i64 },
    /// Control de reproducción
    Control {
        #[command(subcommand)]
        command: ControlCommand,
    },
    /// Letras: leer, escribir o exportar LRC
    Lyrics {
        #[command(subcommand)]
        command: LyricsCommand,
    },
    /// Alinear la letra de una pista (motor local, Windows)
    Align {
        track_id: i64,
        /// local (Windows) — remote llega con la fase de cómputo remoto
        #[arg(long, default_value = "local")]
        engine: String,
        /// LRC de referencia para alinear en vez de la letra guardada
        #[arg(long, value_name = "FILE")]
        text: Option<PathBuf>,
        /// Encolar y salir sin esperar el resultado
        #[arg(long)]
        no_wait: bool,
    },
    /// Analizar ánimo/BPM/tonalidad (SoundEvaluate)
    Analyze {
        /// Pista concreta
        #[arg(conflicts_with = "library")]
        track_id: Option<i64>,
        /// Toda la biblioteca pendiente
        #[arg(long)]
        library: bool,
        /// Tope de pistas al analizar la biblioteca
        #[arg(long)]
        limit: Option<u32>,
        /// Ignorar el caché y recalcular
        #[arg(long)]
        force: bool,
        /// Encolar y salir sin esperar
        #[arg(long)]
        no_wait: bool,
    },
    /// Pistas parecidas a una pista (features + metadata + uso)
    Similar {
        track_id: i64,
        #[arg(long, default_value_t = 20)]
        limit: usize,
    },
    /// Playlists propias
    Playlist {
        #[command(subcommand)]
        command: PlaylistCommand,
    },
    /// Plugins de streaming, búsqueda y servidores autoalojados
    Plugin {
        #[command(subcommand)]
        command: PluginCommand,
    },
    /// Trabajos en segundo plano
    Jobs {
        #[command(subcommand)]
        command: JobsCommand,
    },
    /// Compute peers (fase remota)
    Compute {
        #[command(subcommand)]
        command: ComputeCommand,
    },
    /// Servidor MCP por stdio (para Claude, Cursor, etc.)
    Mcp,
    /// Ejecutar el núcleo Ciacco en primer plano con API loopback hasta Ctrl-C
    Daemon {
        /// No abrir dispositivo de audio (solo API loopback y biblioteca)
        #[arg(long)]
        no_audio: bool,
        /// Habilitar servidor LAN sync (si está habilitado en ajustes)
        #[arg(long)]
        sync: bool,
    },
}

#[derive(Subcommand)]
enum LibraryCommand {
    /// Buscar pistas por título, artista, álbum o género
    Search {
        query: String,
        #[arg(long, default_value_t = 30)]
        limit: usize,
        #[arg(long, default_value_t = 0)]
        offset: usize,
    },
    /// Detalle completo de una pista
    Track { track_id: i64 },
    /// Listar playlists escaneadas y propias
    Playlists,
    /// Reindexar la biblioteca
    Index {
        #[arg(long)]
        no_wait: bool,
    },
}

#[derive(Subcommand)]
enum ControlCommand {
    Pause,
    Resume,
    Stop,
    Toggle,
    Next,
    Previous,
    /// Saltar a un segundo
    Seek {
        seconds: f64,
    },
    /// Volumen en porcentaje (0-100)
    Volume {
        percent: u8,
    },
    /// Aleatorio: toggle (sin argumento), on u off
    Shuffle {
        #[arg(value_enum)]
        state: Option<ShuffleState>,
    },
    /// Repetición: off, all u one (por defecto off)
    Loop {
        #[arg(value_enum)]
        mode: Option<LoopArg>,
    },
    /// Apagado automático: off, end-of-track o minutos (p. ej. 30)
    Sleep {
        #[arg(default_value = "off", value_parser = parse_sleep_spec)]
        spec: SleepSpec,
    },
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum ShuffleState {
    Toggle,
    On,
    Off,
}

#[derive(Clone, Copy, clap::ValueEnum)]
enum LoopArg {
    Off,
    All,
    One,
}

#[derive(Clone, Copy)]
enum SleepSpec {
    Off,
    EndOfTrack,
    Minutes(u32),
}

fn parse_sleep_spec(raw: &str) -> Result<SleepSpec, String> {
    match raw.trim().to_ascii_lowercase().as_str() {
        "off" => Ok(SleepSpec::Off),
        "end-of-track" | "end_of_track" | "end" => Ok(SleepSpec::EndOfTrack),
        other => other
            .parse::<u32>()
            .ok()
            .filter(|minutes| *minutes > 0)
            .map(SleepSpec::Minutes)
            .ok_or_else(|| format!("valor inválido '{raw}': usá off, end-of-track o minutos")),
    }
}

#[derive(Subcommand)]
enum LyricsCommand {
    /// Leer la letra actual
    Get {
        track_id: i64,
        /// Permitir buscar en LRCLIB
        #[arg(long)]
        online: bool,
    },
    /// Escribir un LRC válido (422 si no tiene timestamps)
    Set {
        track_id: i64,
        #[arg(long, value_name = "FILE")]
        file: PathBuf,
        /// Pisar un .lrc existente (deja .bak)
        #[arg(long)]
        overwrite: bool,
    },
    /// Exportar la letra a un archivo LRC
    Export {
        track_id: i64,
        #[arg(long, value_name = "FILE")]
        out: PathBuf,
        #[arg(long)]
        online: bool,
    },
}

#[derive(Subcommand)]
enum PlaylistCommand {
    /// Crear una playlist con ids de pista
    Create {
        name: String,
        #[arg(long, required = true, value_delimiter = ',')]
        tracks: Vec<i64>,
    },
    /// Renombrar y/o reemplazar las pistas de una playlist
    Update {
        name: String,
        #[arg(long)]
        new_name: Option<String>,
        #[arg(long, value_delimiter = ',')]
        tracks: Option<Vec<i64>>,
    },
    /// Añadir pistas sin reemplazar las existentes
    Add {
        name: String,
        #[arg(long, required = true, value_delimiter = ',')]
        tracks: Vec<i64>,
    },
    /// Quitar pistas de una playlist
    Remove {
        name: String,
        #[arg(long, required = true, value_delimiter = ',')]
        tracks: Vec<i64>,
    },
    /// Borrar una playlist propia (nunca un .m3u8 del usuario)
    Delete { name: String },
    /// Listar playlists propias
    List,
}

#[derive(Subcommand)]
enum JobsCommand {
    /// Listar trabajos en memoria
    List,
    /// Estado de un trabajo
    Get { job_id: String },
    /// Cancelar un trabajo
    Cancel { job_id: String },
}

#[derive(Subcommand)]
enum ComputeCommand {
    /// Peers de cómputo emparejados
    Peers,
    /// Emparejar un peer con el string ciacco-pair://
    Pair { pairing: String },
}

#[derive(Subcommand)]
enum PluginCommand {
    /// Listar plugins instalados
    List,
    /// Consultar los índices registry.json configurados
    Marketplace,
    /// Instalar un plugin desde URL (.zip) o carpeta local
    Install {
        source: String,
        #[arg(long)]
        sha256: Option<String>,
    },
    /// Instalar desde el catálogo y, opcionalmente, conectar su servicio
    InstallCatalogue {
        id: String,
        #[arg(long)]
        connect: bool,
    },
    /// Descargar, verificar y arrancar el servicio gestionado de un plugin
    Connect { id: String },
    /// Detener el servicio gestionado de un plugin
    Disconnect { id: String },
    /// Desinstalar un plugin por id
    Uninstall { id: String },
    /// Buscar catálogo usando un plugin instalado
    Search {
        id: String,
        query: String,
        #[arg(long, default_value = "track")]
        kind: String,
        #[arg(long, default_value_t = 0)]
        page: u32,
    },
    /// Resolver URL de stream para un elemento remoto
    Resolve {
        id: String,
        remote_id: String,
        #[arg(long)]
        quality: Option<String>,
    },
    /// Descargar una pista de plugin a la biblioteca offline
    Download {
        id: String,
        remote_id: String,
        #[arg(long)]
        title: Option<String>,
        #[arg(long)]
        artist: Option<String>,
        #[arg(long)]
        album: Option<String>,
        #[arg(long)]
        quality: Option<String>,
    },
    /// Importar playlist remota de un plugin (.m3u8 + dedup local)
    ImportPlaylist {
        id: String,
        remote_id: String,
        #[arg(long)]
        name: Option<String>,
    },
    /// Importar "Me gusta" / favoritos de un plugin
    ImportLikes {
        id: String,
        #[arg(long, default_value_t = 0)]
        page: u32,
    },
    /// Importar artistas seguidos y sus novedades como playlist local
    ImportSubscriptions {
        id: String,
        #[arg(long, default_value_t = 0)]
        page: u32,
    },
}

fn main() {
    let cli = Cli::parse();
    if let Err(err) = run(cli) {
        eprintln!("error: {err}");
        std::process::exit(err.exit_code());
    }
}

fn resolve_app_paths(app_data: Option<&Path>) -> AppPaths {
    match app_data {
        Some(dir) => AppPaths::from_root(dir, dir.join("Playlists")),
        None => {
            let dir = ciacco_core::db::default_app_data_dir();
            let playlists = ciacco_core::db::playlists::default_playlists_dir(&dir);
            AppPaths::from_root(dir, playlists)
        }
    }
}

fn is_headless_capable(command: &Commands) -> bool {
    matches!(
        command,
        Commands::Status
            | Commands::Library { .. }
            | Commands::Analysis { .. }
            | Commands::Similar { .. }
            | Commands::Analyze { .. }
            | Commands::Playlist { .. }
            | Commands::Plugin { .. }
    )
}

fn run(cli: Cli) -> Result<(), CliError> {
    let json = cli.json;
    let paths = resolve_app_paths(cli.app_data.as_deref());
    if let Commands::Daemon { no_audio, sync } = cli.command {
        return daemon(paths, no_audio, sync, json);
    }

    let agent_path = api::agent_info_path(cli.agent.as_deref(), Some(&paths.app_data));
    if is_headless_capable(&cli.command) {
        if let Ok(agent) = Agent::connect(Some(&agent_path), false) {
            return run_with_agent(agent, cli.command, json);
        }
        return run_headless(paths, cli.command, json);
    }

    let agent = Agent::connect(Some(&agent_path), !cli.no_launch)?;
    run_with_agent(agent, cli.command, json)
}

fn run_with_agent(agent: Agent, command: Commands, json: bool) -> Result<(), CliError> {
    match command {
        Commands::Mcp => mcp::serve(agent),
        Commands::Status => {
            let status = agent.get("/v1/status")?;
            if json {
                return print_json(&status);
            }
            print_status(&status);
            Ok(())
        }
        Commands::Library { command } => library(&agent, command, json),
        Commands::Play { track_id, position } => {
            let body = json!({
                "trackId": track_id,
                "positionMs": position.map(|seconds| (seconds * 1000.0).round() as u64),
            });
            let state = agent.post("/v1/playback/play", body)?;
            if json {
                return print_json(&state);
            }
            print_playback(&state);
            Ok(())
        }
        Commands::Playback => {
            let state = agent.get("/v1/playback")?;
            if json {
                return print_json(&state);
            }
            print_playback(&state);
            Ok(())
        }
        Commands::Analysis { track_id } => {
            let analysis = agent.get(&format!("/v1/analysis/{track_id}"))?;
            if json {
                return print_json(&analysis);
            }
            print_analysis(&analysis);
            Ok(())
        }
        Commands::Control { command } => control(&agent, command, json),
        Commands::Lyrics { command } => lyrics(&agent, command, json),
        Commands::Align {
            track_id,
            engine,
            text,
            no_wait,
        } => {
            let reference = match text {
                Some(path) => Some(read_file(&path)?),
                None => None,
            };
            let body = json!({ "engine": engine, "text": reference });
            let started = agent.post(&format!("/v1/lyrics/{track_id}/align"), body)?;
            let job_id = job_id_of(&started)?;
            if no_wait {
                return print_json(&started);
            }
            let job = wait_with_progress(&agent, &job_id, json)?;
            if json {
                return print_json(&job);
            }
            println!(
                "Alineación terminada: {}",
                job["message"].as_str().unwrap_or("ok")
            );
            Ok(())
        }
        Commands::Analyze {
            track_id,
            library,
            limit,
            force,
            no_wait,
        } => analyze(&agent, track_id, library, limit, force, no_wait, json),
        Commands::Similar { track_id, limit } => {
            let similar = agent.get(&format!(
                "/v1/library/tracks/{track_id}/similar?limit={limit}"
            ))?;
            print_similar(&similar, track_id, json)
        }
        Commands::Playlist { command } => playlist(&agent, command, json),
        Commands::Plugin { command } => plugin(&agent, command, json),
        Commands::Jobs { command } => jobs(&agent, command, json),
        Commands::Compute { command } => compute(&agent, command, json),
        Commands::Daemon { .. } => unreachable!("daemon handled before agent dispatch"),
    }
}

fn run_headless(paths: AppPaths, command: Commands, json: bool) -> Result<(), CliError> {
    if let Commands::Analyze {
        track_id: None,
        library: false,
        ..
    } = &command
    {
        return Err(CliError::Usage(
            "indicá una pista (`ciacco analyze 123`) o `--library`".into(),
        ));
    }
    let core = CiaccoCore::boot(
        paths,
        CoreBootConfig {
            enable_audio: false,
            enable_agent_api: false,
            enable_sync: false,
        },
        Arc::new(NullEventSink),
    )
    .map_err(cli_err)?;

    match command {
        Commands::Status => {
            let status = headless_status(&core)?;
            if json {
                return print_json(&status);
            }
            print_status(&status);
            Ok(())
        }
        Commands::Library { command } => match command {
            LibraryCommand::Search {
                query,
                limit,
                offset,
            } => {
                let page = headless_search(&core, &query, limit, offset)?;
                print_search(&page, &query, json)
            }
            LibraryCommand::Track { track_id } => {
                let track = headless_track(&core, track_id)?;
                print_track_detail(&track, json)
            }
            LibraryCommand::Playlists => {
                let body = headless_playlists(&core)?;
                print_library_playlists(&body, json)
            }
            LibraryCommand::Index { no_wait } => {
                let (started, job) = headless_index(&core)?;
                print_index_result(&started, &job, no_wait, json)
            }
        },
        Commands::Similar { track_id, limit } => {
            let similar = headless_similar(&core, track_id, limit)?;
            print_similar(&similar, track_id, json)
        }
        Commands::Analysis { track_id } => {
            let analysis = headless_analysis(&core, track_id)?;
            if json {
                print_json(&analysis)
            } else {
                print_analysis(&analysis);
                Ok(())
            }
        }
        Commands::Analyze {
            track_id,
            library,
            limit,
            force,
            no_wait,
        } => analyze_headless(&core, track_id, library, limit, force, no_wait, json),
        Commands::Playlist { command } => match command {
            PlaylistCommand::Create { name, tracks } => {
                let created = headless_playlist_create(&core, &name, &tracks)?;
                print_playlist_created(&created, &name, json)
            }
            PlaylistCommand::Update {
                name,
                new_name,
                tracks,
            } => {
                let updated =
                    headless_playlist_update(&core, &name, new_name.as_deref(), tracks.as_deref())?;
                print_playlist_updated(&updated, &name, json)
            }
            PlaylistCommand::Add { name, tracks } => {
                let updated = headless_playlist_edit(&core, &name, &tracks, true)?;
                print_playlist_updated(&updated, &name, json)
            }
            PlaylistCommand::Remove { name, tracks } => {
                let updated = headless_playlist_edit(&core, &name, &tracks, false)?;
                print_playlist_updated(&updated, &name, json)
            }
            PlaylistCommand::Delete { name } => {
                let deleted = headless_playlist_delete(&core, &name)?;
                print_playlist_deleted(&deleted, json)
            }
            PlaylistCommand::List => {
                let body = headless_playlists(&core)?;
                print_custom_playlists(&body, json)
            }
        },
        Commands::Plugin { command } => headless_plugin(&core, command, json),
        _ => unreachable!("non-headless command routed to run_headless"),
    }
}

fn daemon(paths: AppPaths, no_audio: bool, sync: bool, json: bool) -> Result<(), CliError> {
    let agent_path = paths.agent_info_path();
    let core = CiaccoCore::boot(
        paths,
        CoreBootConfig {
            enable_audio: !no_audio,
            enable_agent_api: true,
            enable_sync: sync,
        },
        Arc::new(NullEventSink),
    )
    .map_err(cli_err)?;

    let (port, _) = core
        .agent_endpoint()
        .ok_or_else(|| CliError::Other("La API loopback no inició".into()))?;
    let sync_status = core.block_on(core.sync.server_status()).unwrap_or_default();
    let mut status = status_json(&core, &sync_status)?;
    if let Some(obj) = status.as_object_mut() {
        obj.insert("port".to_string(), json!(port));
        obj.insert("agentJson".to_string(), json!(agent_path.to_string_lossy()));
    }

    if json {
        print_json(&status)?;
    } else {
        print_status(&status);
        println!(
            "API loopback: http://127.0.0.1:{port}  ({})",
            agent_path.display()
        );
        println!("Presioná Ctrl-C para detener");
    }
    let _ = std::io::stdout().flush();

    core.block_on(tokio::signal::ctrl_c())
        .map_err(cli_err)?
        .map_err(|err| CliError::Other(format!("Ctrl-C: {err}")))?;
    core.shutdown();
    Ok(())
}

fn cli_err(err: impl std::fmt::Display) -> CliError {
    CliError::Other(err.to_string())
}

fn to_json(value: &impl serde::Serialize) -> Result<Value, CliError> {
    serde_json::to_value(value).map_err(cli_err)
}

fn track_by_id(db: &Database, track_id: i64) -> Result<Track, CliError> {
    db.get_track_by_id(track_id)
        .map_err(cli_err)?
        .ok_or_else(|| CliError::Other(format!("No track with id {track_id}")))
}

fn status_json(core: &CiaccoCore, sync_status: &SyncServerInfo) -> Result<Value, CliError> {
    let track_count = core.db.count_tracks().map_err(cli_err)?;
    let playlist_count = core.db.get_playlists().map_err(cli_err)?.len();
    let playback = core
        .player
        .sync_now_playing(&ciacco_core::sync::discovery::device_name());
    let player = core.snapshot();
    Ok(json!({
        "apiVersion": ciacco_core::agent_api::API_VERSION,
        "appVersion": ciacco_core::core_version(),
        "pid": std::process::id(),
        "library": { "tracks": track_count, "playlists": playlist_count },
        "playback": playback,
        "player": player,
        "sync": {
            "running": sync_status.running,
            "profile": sync_status.profile,
            "trackCount": sync_status.track_count,
            "port": sync_status.port,
        },
        "jobs": core.jobs.list(),
        "capabilities": {
            "analysis": true,
            "clap": core.ml.supports_clap(),
            "lyrics": true,
            "localAlign": cfg!(target_os = "windows"),
            "computePair": false,
        },
    }))
}

fn headless_status(core: &CiaccoCore) -> Result<Value, CliError> {
    let sync_status = SyncServerInfo {
        profile: core.settings.get().sync_profile,
        ..SyncServerInfo::default()
    };
    status_json(core, &sync_status)
}

fn headless_search(
    core: &CiaccoCore,
    query: &str,
    limit: usize,
    offset: usize,
) -> Result<Value, CliError> {
    let search = (!query.trim().is_empty()).then_some(query);
    let limit = limit.clamp(1, 500);
    let tracks = core.db.get_tracks(search).map_err(cli_err)?;
    let total = tracks.len();
    let page: Vec<&Track> = tracks.iter().skip(offset).take(limit).collect();
    Ok(json!({ "total": total, "offset": offset, "tracks": page }))
}

fn headless_track(core: &CiaccoCore, track_id: i64) -> Result<Value, CliError> {
    let track = track_by_id(&core.db, track_id)?;
    to_json(&track)
}

fn headless_playlists(core: &CiaccoCore) -> Result<Value, CliError> {
    let scanned = core.db.get_playlists().map_err(cli_err)?;
    let custom = core.db.get_custom_playlists().map_err(cli_err)?;
    Ok(json!({ "playlists": scanned, "custom": custom }))
}

fn headless_index(core: &CiaccoCore) -> Result<(Value, Value), CliError> {
    let (job_id, _) = core.jobs.create("index", None, None);
    core.jobs.start(&job_id);
    core.jobs.progress(&job_id, 0.0, "indexando biblioteca");
    match core.indexer.index_all_sync(&core.db) {
        Ok(count) => {
            core.jobs
                .progress(&job_id, 1.0, &format!("{count} pistas actualizadas"));
            core.jobs.complete(&job_id);
        }
        Err(err) => {
            let msg = err.to_string();
            core.jobs.fail(&job_id, &msg);
            return Err(CliError::JobFailed(msg));
        }
    }
    let job = core
        .jobs
        .get(&job_id)
        .ok_or_else(|| CliError::Other("No pude leer el estado del trabajo".into()))?;
    let job_val = to_json(&job)?;
    let started = json!({ "jobId": job_id, "state": "done", "message": job_val["message"] });
    Ok((started, job_val))
}

fn headless_similar(core: &CiaccoCore, track_id: i64, limit: usize) -> Result<Value, CliError> {
    let limit = limit.clamp(1, 200);
    let target_track = track_by_id(&core.db, track_id)?;
    let target_analysis = core
        .db
        .get_audio_hash(track_id)
        .map_err(cli_err)?
        .and_then(|hash| core.db.get_track_analysis(&hash).ok().flatten());

    if let Some(analysis) = target_analysis {
        let candidates = core.db.get_all_analyses_with_tracks().map_err(cli_err)?;
        let scored = ciacco_core::ml::find_similar_tracks_scored(
            &(target_track, analysis),
            &candidates,
            limit,
        );
        if !scored.is_empty() {
            return to_json(&scored);
        }
    }

    let similar = core
        .db
        .find_similar_tracks(track_id, limit)
        .map_err(cli_err)?;
    to_json(&similar)
}

fn headless_playlist_create(
    core: &CiaccoCore,
    name: &str,
    tracks: &[i64],
) -> Result<Value, CliError> {
    let body = json!({"name": name, "trackIds": tracks});
    agent_api::create_playlist(body.to_string().as_bytes(), &core.db).map_err(cli_err)
}

fn headless_playlist_update(
    core: &CiaccoCore,
    name: &str,
    new_name: Option<&str>,
    tracks: Option<&[i64]>,
) -> Result<Value, CliError> {
    let body = json!({"name": name, "newName": new_name, "trackIds": tracks});
    agent_api::update_playlist(body.to_string().as_bytes(), &core.db).map_err(cli_err)
}

fn headless_playlist_edit(
    core: &CiaccoCore,
    name: &str,
    tracks: &[i64],
    add: bool,
) -> Result<Value, CliError> {
    let body = json!({"name": name, "op": if add { "add" } else { "remove" }, "trackIds": tracks});
    agent_api::edit_playlist_tracks(body.to_string().as_bytes(), &core.db).map_err(cli_err)
}

fn headless_playlist_delete(core: &CiaccoCore, name: &str) -> Result<Value, CliError> {
    let body = json!({"name": name});
    agent_api::delete_playlist(body.to_string().as_bytes(), &core.db).map_err(cli_err)
}

fn headless_analysis(core: &CiaccoCore, track_id: i64) -> Result<Value, CliError> {
    let hash = core
        .db
        .get_audio_hash(track_id)
        .map_err(cli_err)?
        .ok_or_else(|| CliError::Other("La pista no tiene audioHash; indexá primero".into()))?;
    let analysis = core
        .db
        .get_track_analysis(&hash)
        .map_err(cli_err)?
        .ok_or_else(|| CliError::Other("La pista no ha sido analizada todavía".into()))?;
    to_json(&analysis)
}

fn file_mtime_ms(path: &Path) -> i64 {
    std::fs::metadata(path)
        .and_then(|meta| meta.modified())
        .ok()
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|elapsed| elapsed.as_millis() as i64)
        .unwrap_or(0)
}

fn pending_analysis_tracks(db: &Database, limit: Option<u32>, force: bool) -> Vec<Track> {
    let mut pending = Vec::new();
    let Ok(tracks) = db.get_tracks(None) else {
        return pending;
    };
    for track in tracks {
        if limit.is_some_and(|max| pending.len() >= max as usize) {
            break;
        }
        let path = Path::new(&track.path);
        let Ok(metadata) = std::fs::metadata(path) else {
            continue;
        };
        if !metadata.is_file() {
            continue;
        }
        if !force {
            let up_to_date = db
                .get_audio_hash(track.id)
                .ok()
                .flatten()
                .and_then(|hash| db.get_track_analysis(&hash).ok().flatten())
                .is_some_and(|existing| {
                    existing.analyzer_version == ANALYZER_VERSION
                        && existing.file_size == metadata.len() as i64
                        && existing.file_mtime == file_mtime_ms(path)
                });
            if up_to_date {
                continue;
            }
        }
        pending.push(track);
    }
    pending
}

fn analyze_track_row(core: &CiaccoCore, track: &Track, force: bool) -> Result<(), String> {
    let path = Path::new(&track.path);
    let audio_hash = match core
        .db
        .get_audio_hash(track.id)
        .map_err(|e| e.to_string())?
    {
        Some(hash) => hash,
        None => {
            let hash = ciacco_core::sync::manifest::compute_partial_sha256(path)?;
            core.db
                .set_audio_hash(track.id, &hash)
                .map_err(|e| e.to_string())?;
            hash
        }
    };
    let metadata =
        std::fs::metadata(path).map_err(|e| format!("Could not read '{}': {e}", track.path))?;
    let file_size = metadata.len() as i64;
    let file_mtime = file_mtime_ms(path);

    if !force
        && core
            .db
            .get_track_analysis(&audio_hash)
            .map_err(|e| e.to_string())?
            .is_some_and(|existing| {
                existing.analyzer_version == ANALYZER_VERSION
                    && existing.file_size == file_size
                    && existing.file_mtime == file_mtime
            })
    {
        return Ok(());
    }

    let analysis = core
        .ml
        .analyze_to_track_analysis(
            path,
            &core.paths.models_dir(),
            &audio_hash,
            file_size,
            file_mtime,
        )
        .map_err(|e| e.to_string())?;
    core.db
        .save_track_analysis(&analysis)
        .map_err(|e| e.to_string())?;
    Ok(())
}

fn analyze_headless(
    core: &CiaccoCore,
    track_id: Option<i64>,
    library: bool,
    limit: Option<u32>,
    force: bool,
    no_wait: bool,
    json: bool,
) -> Result<(), CliError> {
    if track_id.is_none() && !library {
        return Err(CliError::Usage(
            "indicá una pista (`ciacco analyze 123`) o `--library`".into(),
        ));
    }
    let tracks = match track_id {
        Some(id) => vec![track_by_id(&core.db, id)?],
        None => pending_analysis_tracks(&core.db, limit, force),
    };
    let (job_id, _) = core.jobs.create("analyze", track_id, None);
    core.jobs.start(&job_id);
    let total = tracks.len();
    let mut failures = 0usize;
    let mut last_error = String::new();
    for (index, track) in tracks.iter().enumerate() {
        let message = format!("{}/{} · {}", index + 1, total, track.title);
        core.jobs
            .progress(&job_id, index as f32 / total as f32, &message);
        if !json && !no_wait && total > 1 {
            let line = format!("{:.0}% {message}", (index as f64 / total as f64) * 100.0);
            eprint!("\r{line:<70}");
        }
        if let Err(err) = analyze_track_row(core, track, force) {
            failures += 1;
            last_error = err;
        }
    }
    if !json && !no_wait && total > 1 {
        eprintln!();
    }
    if total > 0 && failures == total {
        core.jobs.fail(&job_id, &last_error);
        return Err(CliError::JobFailed(last_error));
    }
    let summary = if total == 0 {
        "Sin pistas pendientes".to_string()
    } else {
        format!("{} pista(s) analizada(s)", total - failures)
    };
    core.jobs.progress(&job_id, 1.0, &summary);
    core.jobs.complete(&job_id);

    if no_wait {
        return print_json(&json!({ "jobId": job_id, "state": "done", "message": summary }));
    }
    match track_id {
        Some(id) => {
            let hash = core
                .db
                .get_audio_hash(id)
                .map_err(cli_err)?
                .ok_or_else(|| CliError::Other("La pista no tiene audioHash".into()))?;
            let analysis = core
                .db
                .get_track_analysis(&hash)
                .map_err(cli_err)?
                .ok_or_else(|| CliError::Other("La pista no tiene análisis guardado".into()))?;
            let value = to_json(&analysis)?;
            if json {
                print_json(&value)
            } else {
                print_analysis(&value);
                Ok(())
            }
        }
        None => {
            let job = core
                .jobs
                .get(&job_id)
                .ok_or_else(|| CliError::Other("No pude leer el estado del trabajo".into()))?;
            let job_val = to_json(&job)?;
            if json {
                return print_json(&job_val);
            }
            println!(
                "{}",
                job_val["message"].as_str().unwrap_or("Análisis terminado")
            );
            Ok(())
        }
    }
}

fn library(agent: &Agent, command: LibraryCommand, json: bool) -> Result<(), CliError> {
    match command {
        LibraryCommand::Search {
            query,
            limit,
            offset,
        } => {
            let page = agent.get(&format!(
                "/v1/library/tracks?search={}&limit={limit}&offset={offset}",
                api::encode(&query)
            ))?;
            print_search(&page, &query, json)
        }
        LibraryCommand::Track { track_id } => {
            let track = agent.get(&format!("/v1/library/tracks/{track_id}"))?;
            print_track_detail(&track, json)
        }
        LibraryCommand::Playlists => {
            let body = agent.get("/v1/library/playlists")?;
            print_library_playlists(&body, json)
        }
        LibraryCommand::Index { no_wait } => {
            let started = agent.post_empty("/v1/library/index")?;
            let job_id = job_id_of(&started)?;
            if no_wait {
                return print_json(&started);
            }
            let job = wait_with_progress(agent, &job_id, json)?;
            print_index_result(&started, &job, false, json)
        }
    }
}

fn print_search(page: &Value, query: &str, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(page);
    }
    let tracks = page["tracks"].as_array().cloned().unwrap_or_default();
    let total = page["total"].as_u64().unwrap_or(0);
    println!(
        "{} resultado(s) de \"{}\" (mostrando {})",
        total,
        query,
        tracks.len()
    );
    for track in tracks {
        println!("{}", track_line(&track));
    }
    Ok(())
}

fn print_track_detail(track: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(track);
    }
    println!("{}", bold(&track_line(track)));
    println!("path  {}", track["path"].as_str().unwrap_or(""));
    let genres = track["genres"]
        .as_array()
        .map(|genres| {
            genres
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    println!(
        "género {} · año {} · pistas {}",
        if genres.is_empty() { "—" } else { &genres },
        value_or(&track["year"], "—"),
        value_or(&track["trackNumber"], "—"),
    );
    println!(
        "reproducciones {} · saltos {} · rating {} · favorita {}",
        value_or(&track["playCount"], "0"),
        value_or(&track["skipCount"], "0"),
        value_or(&track["rating"], "—"),
        value_or(&track["love"], "no"),
    );
    Ok(())
}

fn print_library_playlists(body: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(body);
    }
    let custom = body["custom"].as_array().cloned().unwrap_or_default();
    let scanned = body["playlists"].as_array().cloned().unwrap_or_default();
    println!("Playlists propias ({})", custom.len());
    for item in custom {
        println!(
            "  {}  ({} pistas)",
            item["name"].as_str().unwrap_or("?"),
            item["trackPaths"].as_array().map(Vec::len).unwrap_or(0)
        );
    }
    println!("Playlists escaneadas ({})", scanned.len());
    for item in scanned {
        println!(
            "  {}  ({} pistas)",
            item["name"].as_str().unwrap_or("?"),
            item["trackCount"].as_u64().unwrap_or(0)
        );
    }
    Ok(())
}

fn print_index_result(
    started: &Value,
    job: &Value,
    no_wait: bool,
    json: bool,
) -> Result<(), CliError> {
    if no_wait {
        return print_json(started);
    }
    if json {
        return print_json(job);
    }
    println!(
        "Biblioteca indexada: {}",
        job["message"].as_str().unwrap_or("ok")
    );
    Ok(())
}

fn print_similar(similar: &Value, track_id: i64, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(similar);
    }
    let items = similar.as_array().cloned().unwrap_or_default();
    println!("{} pistas parecidas a #{}", items.len(), track_id);
    for item in items {
        let score = item["score"].as_f64().unwrap_or(0.0);
        println!("{:>5.0}%  {}", score * 100.0, track_line(&item["track"]));
    }
    Ok(())
}

fn control(agent: &Agent, command: ControlCommand, json: bool) -> Result<(), CliError> {
    let (action, body) = match command {
        ControlCommand::Pause => ("pause", json!({})),
        ControlCommand::Resume => ("resume", json!({})),
        ControlCommand::Stop => ("stop", json!({})),
        ControlCommand::Toggle => ("toggle", json!({})),
        ControlCommand::Next => ("next", json!({})),
        ControlCommand::Previous => ("previous", json!({})),
        ControlCommand::Seek { seconds } => (
            "seek",
            json!({ "positionMs": (seconds.max(0.0) * 1000.0).round() as u64 }),
        ),
        ControlCommand::Volume { percent } => (
            "volume",
            json!({ "volume": percent.min(100) as f32 / 100.0 }),
        ),
        ControlCommand::Shuffle { state } => (
            "shuffle",
            match state.unwrap_or(ShuffleState::Toggle) {
                ShuffleState::Toggle => json!({}),
                ShuffleState::On => json!({ "enabled": true }),
                ShuffleState::Off => json!({ "enabled": false }),
            },
        ),
        ControlCommand::Loop { mode } => (
            "loop",
            json!({
                "loopMode": match mode.unwrap_or(LoopArg::Off) {
                    LoopArg::Off => "off",
                    LoopArg::All => "all",
                    LoopArg::One => "one",
                }
            }),
        ),
        ControlCommand::Sleep { spec } => (
            "sleep",
            json!({
                "sleepTimer": match spec {
                    SleepSpec::Off => json!({ "kind": "off" }),
                    SleepSpec::EndOfTrack => json!({ "kind": "end_of_track" }),
                    SleepSpec::Minutes(minutes) => json!({ "kind": "minutes", "minutes": minutes }),
                }
            }),
        ),
    };
    let result = agent.post(&format!("/v1/playback/{action}"), body)?;
    if json {
        return print_json(&result);
    }
    print_playback(&result);
    Ok(())
}

fn lyrics(agent: &Agent, command: LyricsCommand, json: bool) -> Result<(), CliError> {
    match command {
        LyricsCommand::Get { track_id, online } => {
            let query = if online { "?online=1" } else { "" };
            let lyrics = agent.get(&format!("/v1/lyrics/{track_id}{query}"))?;
            if json {
                return print_json(&lyrics);
            }
            print_lyrics_summary(&lyrics);
            if let Some(text) = lyrics["text"].as_str() {
                println!();
                println!("{text}");
            }
            Ok(())
        }
        LyricsCommand::Set {
            track_id,
            file,
            overwrite,
        } => {
            let lrc = read_file(&file)?;
            let result = agent.post(
                &format!("/v1/lyrics/{track_id}"),
                json!({ "lrc": lrc, "overwrite": overwrite }),
            )?;
            if json {
                return print_json(&result);
            }
            println!(
                "Letra de #{} guardada en {}",
                track_id,
                match result["saved"].as_str() {
                    Some("sidecar") => "el archivo .lrc junto a la pista",
                    _ => "el almacén privado de la app",
                }
            );
            Ok(())
        }
        LyricsCommand::Export {
            track_id,
            out,
            online,
        } => {
            let query = if online { "?online=1" } else { "" };
            let lyrics = agent.get(&format!("/v1/lyrics/{track_id}{query}"))?;
            if json {
                print_json(&lyrics)?;
            }
            let lrc = lrc_from_lines(&lyrics);
            std::fs::write(&out, lrc).map_err(|err| {
                CliError::Other(format!("No pude escribir {}: {err}", out.display()))
            })?;
            if !json {
                println!("Letra exportada a {}", out.display());
            }
            Ok(())
        }
    }
}

fn analyze(
    agent: &Agent,
    track_id: Option<i64>,
    library: bool,
    limit: Option<u32>,
    force: bool,
    no_wait: bool,
    json: bool,
) -> Result<(), CliError> {
    if track_id.is_none() && !library {
        return Err(CliError::Usage(
            "indicá una pista (`ciacco analyze 123`) o `--library`".into(),
        ));
    }
    let body = match track_id {
        Some(id) => json!({ "trackIds": [id], "force": force }),
        None => json!({ "limit": limit, "force": force }),
    };
    let started = agent.post("/v1/analysis", body)?;
    let job_id = job_id_of(&started)?;
    if no_wait {
        return print_json(&started);
    }
    let job = wait_with_progress(agent, &job_id, json)?;
    match track_id {
        Some(id) => {
            let analysis = agent.get(&format!("/v1/analysis/{id}"))?;
            if json {
                print_json(&analysis)
            } else {
                print_analysis(&analysis);
                Ok(())
            }
        }
        None => {
            if json {
                return print_json(&job);
            }
            println!(
                "{}",
                job["message"].as_str().unwrap_or("Análisis terminado")
            );
            Ok(())
        }
    }
}

fn playlist(agent: &Agent, command: PlaylistCommand, json: bool) -> Result<(), CliError> {
    match command {
        PlaylistCommand::Create { name, tracks } => {
            let created = agent.post(
                "/v1/library/playlists",
                json!({ "name": name, "trackIds": tracks }),
            )?;
            print_playlist_created(&created, &name, json)
        }
        PlaylistCommand::Update {
            name,
            new_name,
            tracks,
        } => {
            let updated = agent.post(
                "/v1/library/playlists/update",
                json!({ "name": name, "newName": new_name, "trackIds": tracks }),
            )?;
            print_playlist_updated(&updated, &name, json)
        }
        PlaylistCommand::Add { name, tracks } => {
            let updated = agent.post(
                "/v1/library/playlists/tracks",
                json!({ "name": name, "op": "add", "trackIds": tracks }),
            )?;
            print_playlist_updated(&updated, &name, json)
        }
        PlaylistCommand::Remove { name, tracks } => {
            let updated = agent.post(
                "/v1/library/playlists/tracks",
                json!({ "name": name, "op": "remove", "trackIds": tracks }),
            )?;
            print_playlist_updated(&updated, &name, json)
        }
        PlaylistCommand::Delete { name } => {
            let deleted = agent.post("/v1/library/playlists/delete", json!({ "name": name }))?;
            print_playlist_deleted(&deleted, json)
        }
        PlaylistCommand::List => {
            let body = agent.get("/v1/library/playlists")?;
            print_custom_playlists(&body, json)
        }
    }
}

fn print_playlist_created(created: &Value, name: &str, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(created);
    }
    println!(
        "Playlist \"{}\" creada con {} pista(s)",
        created["name"].as_str().unwrap_or(name),
        created["trackPaths"].as_array().map(Vec::len).unwrap_or(0)
    );
    Ok(())
}

fn print_playlist_updated(updated: &Value, name: &str, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(updated);
    }
    println!(
        "Playlist \"{}\" actualizada ({} pistas)",
        updated["name"].as_str().unwrap_or(name),
        updated["trackPaths"].as_array().map(Vec::len).unwrap_or(0)
    );
    Ok(())
}

fn print_playlist_deleted(deleted: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(deleted);
    }
    println!(
        "Playlist \"{}\" borrada",
        deleted["name"].as_str().unwrap_or("?")
    );
    Ok(())
}

fn print_custom_playlists(body: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(body);
    }
    let items = body["custom"].as_array().cloned().unwrap_or_default();
    if items.is_empty() {
        println!("0 playlists propias");
    }
    for item in items {
        println!(
            "{}  ({} pistas)",
            item["name"].as_str().unwrap_or("?"),
            item["trackPaths"].as_array().map(Vec::len).unwrap_or(0)
        );
    }
    Ok(())
}

fn jobs(agent: &Agent, command: JobsCommand, json: bool) -> Result<(), CliError> {
    match command {
        JobsCommand::List => {
            let jobs = agent.get("/v1/jobs")?;
            if json {
                return print_json(&jobs);
            }
            let items = jobs.as_array().cloned().unwrap_or_default();
            if items.is_empty() {
                println!("Sin trabajos");
            }
            for job in items {
                print_job(&job);
            }
            Ok(())
        }
        JobsCommand::Get { job_id } => {
            let job = agent.get(&format!("/v1/jobs/{job_id}"))?;
            if json {
                return print_json(&job);
            }
            print_job(&job);
            Ok(())
        }
        JobsCommand::Cancel { job_id } => {
            let result = agent.post_empty(&format!("/v1/jobs/{job_id}/cancel"))?;
            if json {
                return print_json(&result);
            }
            println!("Trabajo {job_id} cancelado");
            Ok(())
        }
    }
}

fn print_job(job: &Value) {
    println!(
        "{}  {}  {}  {:.0}%  {}",
        job["id"].as_str().unwrap_or("?"),
        job["kind"].as_str().unwrap_or("?"),
        job["state"].as_str().unwrap_or("?"),
        job["progress"].as_f64().unwrap_or(0.0) * 100.0,
        job["message"].as_str().unwrap_or("")
    );
    if let Some(error) = job["error"].as_str() {
        println!("error: {error}");
    }
}

fn compute(agent: &Agent, command: ComputeCommand, json: bool) -> Result<(), CliError> {
    match command {
        ComputeCommand::Peers => {
            let peers = agent.get("/v1/compute/peers")?;
            if json {
                return print_json(&peers);
            }
            let items = peers.as_array().cloned().unwrap_or_default();
            if items.is_empty() {
                println!("Sin peers de cómputo emparejados");
            }
            for peer in items {
                println!(
                    "{}  {}",
                    peer["name"].as_str().unwrap_or("peer"),
                    peer["url"].as_str().unwrap_or("")
                );
            }
            Ok(())
        }
        ComputeCommand::Pair { pairing } => {
            let result = agent.post("/v1/compute/pair", json!({ "pairing": pairing }))?;
            if json {
                return print_json(&result);
            }
            println!("{result}");
            Ok(())
        }
    }
}

fn is_http_source(source: &str) -> bool {
    source
        .get(..7)
        .is_some_and(|p| p.eq_ignore_ascii_case("http://"))
        || source
            .get(..8)
            .is_some_and(|p| p.eq_ignore_ascii_case("https://"))
}

fn plugin(agent: &Agent, command: PluginCommand, json: bool) -> Result<(), CliError> {
    match command {
        PluginCommand::List => {
            let list = agent.get("/v1/plugins")?;
            print_plugins(&list, json)
        }
        PluginCommand::Marketplace => {
            let items = agent.get("/v1/plugins/marketplace")?;
            print_marketplace(&items, json)
        }
        PluginCommand::Install { source, sha256 } => {
            let body = if is_http_source(&source) {
                json!({ "url": source, "sha256": sha256 })
            } else {
                json!({ "dir": source })
            };
            let info = agent.post("/v1/plugins/install", body)?;
            if json {
                return print_json(&info);
            }
            println!(
                "Plugin instalado: {} ({})",
                info["manifest"]["id"].as_str().unwrap_or("?"),
                info["manifest"]["version"].as_str().unwrap_or("?")
            );
            Ok(())
        }
        PluginCommand::InstallCatalogue { id, connect } => {
            let _ = agent.post("/v1/plugins/install-catalogue", json!({ "id": id }))?;
            let info = if connect {
                agent.post(
                    &format!("/v1/plugins/{}/connect", api::encode(&id)),
                    json!({}),
                )?
            } else {
                json!({ "id": id, "installed": true })
            };
            if json {
                return print_json(&info);
            }
            println!(
                "Plugin de catálogo instalado: {id}{}",
                if connect { " y servicio conectado" } else { "" }
            );
            Ok(())
        }
        PluginCommand::Connect { id } => {
            let info = agent.post(
                &format!("/v1/plugins/{}/connect", api::encode(&id)),
                json!({}),
            )?;
            if json {
                return print_json(&info);
            }
            println!("Servicio conectado: {id}");
            Ok(())
        }
        PluginCommand::Disconnect { id } => {
            let info = agent.post(
                &format!("/v1/plugins/{}/disconnect", api::encode(&id)),
                json!({}),
            )?;
            if json {
                return print_json(&info);
            }
            println!("Servicio desconectado: {id}");
            Ok(())
        }
        PluginCommand::Uninstall { id } => {
            let res = agent.post(
                &format!("/v1/plugins/{}/uninstall", api::encode(&id)),
                json!({}),
            )?;
            if json {
                return print_json(&res);
            }
            println!("Plugin \"{id}\" desinstalado");
            Ok(())
        }
        PluginCommand::Search {
            id,
            query,
            kind,
            page,
        } => {
            let res = agent.get(&format!(
                "/v1/plugins/{}/search?q={}&kind={}&page={page}",
                api::encode(&id),
                api::encode(&query),
                api::encode(&kind)
            ))?;
            print_plugin_search(&res, json)
        }
        PluginCommand::Resolve {
            id,
            remote_id,
            quality,
        } => {
            let resolved = agent.post(
                &format!("/v1/plugins/{}/resolve", api::encode(&id)),
                json!({ "remoteId": remote_id, "quality": quality }),
            )?;
            print_resolved_stream(&resolved, json)
        }
        PluginCommand::Download {
            id,
            remote_id,
            title,
            artist,
            album,
            quality,
        } => {
            let res = agent.post(
                &format!("/v1/plugins/{}/download", api::encode(&id)),
                json!({
                    "remoteId": remote_id,
                    "title": title,
                    "artists": artist.into_iter().collect::<Vec<_>>(),
                    "album": album,
                    "quality": quality
                }),
            )?;
            print_download_result(&res, json)
        }
        PluginCommand::ImportPlaylist {
            id,
            remote_id,
            name,
        } => {
            let res = agent.post(
                &format!("/v1/plugins/{}/import/playlist", api::encode(&id)),
                json!({ "remoteId": remote_id, "name": name }),
            )?;
            print_import_playlist_report(&res, json)
        }
        PluginCommand::ImportLikes { id, page } => {
            let res = agent.post(
                &format!("/v1/plugins/{}/import/likes", api::encode(&id)),
                json!({ "page": page }),
            )?;
            print_import_likes_report(&res, json)
        }
        PluginCommand::ImportSubscriptions { id, page } => {
            let res = agent.post(
                &format!("/v1/plugins/{}/import/subscriptions", api::encode(&id)),
                json!({ "page": page }),
            )?;
            print_import_subscriptions_report(&res, json)
        }
    }
}

fn headless_plugin(core: &CiaccoCore, command: PluginCommand, json: bool) -> Result<(), CliError> {
    match command {
        PluginCommand::List => {
            let list = to_json(&core.plugins.list_plugins().map_err(cli_err)?)?;
            print_plugins(&list, json)
        }
        PluginCommand::Marketplace => {
            let items = to_json(
                &core
                    .plugins
                    .discover_plugin_catalogue(ciacco_core::plugins::RegistryRefresh::All)
                    .map_err(cli_err)?
                    .entries,
            )?;
            print_marketplace(&items, json)
        }
        PluginCommand::Install { source, sha256 } => {
            let info = if is_http_source(&source) {
                core.plugins
                    .install_from_url(&source, sha256.as_deref())
                    .map_err(cli_err)?
            } else {
                core.plugins
                    .install_from_dir(Path::new(&source))
                    .map_err(cli_err)?
            };
            let val = to_json(&info)?;
            if json {
                return print_json(&val);
            }
            println!(
                "Plugin instalado: {} ({})",
                info.manifest.id, info.manifest.version
            );
            Ok(())
        }
        PluginCommand::InstallCatalogue { id, connect } => {
            let entry = core
                .plugins
                .discover_plugin_catalogue(ciacco_core::plugins::RegistryRefresh::All)
                .map_err(cli_err)?
                .entries
                .into_iter()
                .find(|entry| entry.id == id)
                .ok_or_else(|| CliError::Other(format!("No hay plugin '{id}' en el catálogo")))?;
            let mut info = match core.plugins.get_plugin(&id) {
                Ok(current) if current.manifest.version == entry.version => current,
                _ => core
                    .plugins
                    .install_catalogue_entry(&entry)
                    .map_err(cli_err)?,
            };
            if connect {
                info = core.plugins.connect_plugin(&id).map_err(cli_err)?;
            }
            let val = to_json(&info)?;
            if json {
                return print_json(&val);
            }
            println!(
                "Plugin de catálogo instalado: {id}{}",
                if connect { " y servicio conectado" } else { "" }
            );
            Ok(())
        }
        PluginCommand::Connect { id } => {
            let info = core.plugins.connect_plugin(&id).map_err(cli_err)?;
            let val = to_json(&info)?;
            if json {
                return print_json(&val);
            }
            println!("Servicio conectado: {id}");
            Ok(())
        }
        PluginCommand::Disconnect { id } => {
            let info = core.plugins.disconnect_plugin(&id).map_err(cli_err)?;
            let val = to_json(&info)?;
            if json {
                return print_json(&val);
            }
            println!("Servicio desconectado: {id}");
            Ok(())
        }
        PluginCommand::Uninstall { id } => {
            core.plugins.uninstall(&id).map_err(cli_err)?;
            let val = json!({ "uninstalled": true, "id": id });
            if json {
                return print_json(&val);
            }
            println!("Plugin \"{id}\" desinstalado");
            Ok(())
        }
        PluginCommand::Search {
            id,
            query,
            kind,
            page,
        } => {
            let res = to_json(
                &core
                    .plugins
                    .search(&id, &query, &kind, page)
                    .map_err(cli_err)?,
            )?;
            print_plugin_search(&res, json)
        }
        PluginCommand::Resolve {
            id,
            remote_id,
            quality,
        } => {
            let resolved = to_json(
                &core
                    .plugins
                    .resolve_stream(&id, &remote_id, quality.as_deref())
                    .map_err(cli_err)?,
            )?;
            print_resolved_stream(&resolved, json)
        }
        PluginCommand::Download {
            id,
            remote_id,
            title,
            artist,
            album,
            quality,
        } => {
            let track = PluginTrack {
                remote_id: remote_id.clone(),
                title: title.unwrap_or(remote_id),
                artists: artist.into_iter().collect(),
                album: album.unwrap_or_default(),
                duration_ms: 0,
                artwork_url: None,
                ..Default::default()
            };
            let res = to_json(
                &core
                    .download_plugin_track(&id, &track, quality.as_deref())
                    .map_err(cli_err)?,
            )?;
            print_download_result(&res, json)
        }
        PluginCommand::ImportPlaylist {
            id,
            remote_id,
            name,
        } => {
            let res = to_json(
                &core
                    .import_plugin_playlist(&id, &remote_id, name.as_deref())
                    .map_err(cli_err)?,
            )?;
            print_import_playlist_report(&res, json)
        }
        PluginCommand::ImportLikes { id, page } => {
            let res = to_json(&core.import_plugin_likes(&id, page).map_err(cli_err)?)?;
            print_import_likes_report(&res, json)
        }
        PluginCommand::ImportSubscriptions { id, page } => {
            let res = to_json(
                &core
                    .import_plugin_subscriptions(&id, page)
                    .map_err(cli_err)?,
            )?;
            print_import_subscriptions_report(&res, json)
        }
    }
}

fn print_plugins(list: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(list);
    }
    let items = list.as_array().cloned().unwrap_or_default();
    if items.is_empty() {
        println!("0 plugins instalados");
    }
    for item in items {
        let id = item["manifest"]["id"].as_str().unwrap_or("?");
        let name = item["manifest"]["name"].as_str().unwrap_or("?");
        let version = item["manifest"]["version"].as_str().unwrap_or("?");
        let enabled = item["enabled"].as_bool().unwrap_or(true);
        println!(
            "{id}  {name} v{version}  {}",
            if enabled {
                green("activo")
            } else {
                dim("desactivado")
            }
        );
    }
    Ok(())
}

fn print_marketplace(items: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(items);
    }
    let rows = items.as_array().cloned().unwrap_or_default();
    if rows.is_empty() {
        println!("0 plugins en los índices configurados");
    }
    for item in rows {
        println!(
            "{}  {} v{}  {}",
            item["id"].as_str().unwrap_or("?"),
            item["name"].as_str().unwrap_or("?"),
            item["version"].as_str().unwrap_or("?"),
            dim(item["description"].as_str().unwrap_or(""))
        );
        if let Some(audio) = item["accountRequirements"]["audio"].as_str() {
            println!("   audio: {audio}");
        }
        if let Some(lossless) = item["accountRequirements"]["lossless"].as_str() {
            println!("   sin pérdida: {lossless}");
        }
    }
    Ok(())
}

fn print_plugin_search(res: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(res);
    }
    let items = res["items"].as_array().cloned().unwrap_or_default();
    if items.is_empty() {
        println!("0 resultados");
    }
    for item in items {
        let kind = item["kind"].as_str().unwrap_or("track");
        let id = item["remoteId"].as_str().unwrap_or("?");
        let title = item["title"].as_str().unwrap_or("?");
        let artists = item["artists"]
            .as_array()
            .map(|a| {
                a.iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        println!("[{kind}] {id}  {title} — {artists}");
    }
    Ok(())
}

fn print_resolved_stream(resolved: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(resolved);
    }
    println!(
        "{} ({})",
        resolved["url"].as_str().unwrap_or(""),
        resolved["mime"].as_str().unwrap_or("audio/*")
    );
    Ok(())
}

fn print_download_result(res: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(res);
    }
    println!(
        "Descargado en {} ({} bytes{})",
        res["localPath"].as_str().unwrap_or("?"),
        res["bytesWritten"].as_u64().unwrap_or(0),
        if res["reusedExisting"].as_bool().unwrap_or(false) {
            ", reutilizado"
        } else {
            ""
        }
    );
    Ok(())
}

fn print_import_playlist_report(res: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(res);
    }
    println!(
        "Playlist \"{}\" ({} pistas: {} locales, {} remotas)",
        res["playlistName"].as_str().unwrap_or("?"),
        res["totalTracks"].as_u64().unwrap_or(0),
        res["matchedLocal"].as_u64().unwrap_or(0),
        res["remoteOnly"].as_u64().unwrap_or(0),
    );
    if res["incomplete"].as_bool() == Some(true) {
        println!("Aviso: la fuente no devolvió todas las páginas; se conservó lo importado.");
    }
    Ok(())
}

fn print_import_likes_report(res: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(res);
    }
    println!(
        "Favoritos ({} pistas: {} locales marcadas, {} remotas)",
        res["totalTracks"].as_u64().unwrap_or(0),
        res["lovedLocal"].as_u64().unwrap_or(0),
        res["remoteOnly"].as_u64().unwrap_or(0),
    );
    if res["incomplete"].as_bool() == Some(true) {
        println!("Aviso: la fuente falló antes del final; se conservó lo importado.");
    }
    Ok(())
}

fn print_import_subscriptions_report(res: &Value, json: bool) -> Result<(), CliError> {
    if json {
        return print_json(res);
    }
    println!(
        "Suscripciones \"{}\" ({} artistas, {} pistas: {} locales, {} remotas)",
        res["playlistName"].as_str().unwrap_or("?"),
        res["artistCount"].as_u64().unwrap_or(0),
        res["totalTracks"].as_u64().unwrap_or(0),
        res["matchedLocal"].as_u64().unwrap_or(0),
        res["remoteOnly"].as_u64().unwrap_or(0),
    );
    if res["incomplete"].as_bool() == Some(true) {
        println!("Aviso: la fuente falló antes del final; se conservó lo importado.");
    }
    Ok(())
}

// --- output helpers ---

fn print_json(value: &Value) -> Result<(), CliError> {
    println!(
        "{}",
        serde_json::to_string_pretty(value).map_err(|err| CliError::Other(err.to_string()))?
    );
    Ok(())
}

fn stdout_tty() -> bool {
    std::io::stdout().is_terminal()
}

fn styled(code: &str, text: &str) -> String {
    if stdout_tty() {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

fn bold(text: &str) -> String {
    styled("1", text)
}

fn dim(text: &str) -> String {
    styled("2", text)
}

fn green(text: &str) -> String {
    styled("32", text)
}

fn print_status(status: &Value) {
    println!(
        "{} {}  {}",
        bold("Ciacco"),
        status["appVersion"].as_str().unwrap_or(""),
        dim(&format!(
            "API v{} · pid {}",
            status["apiVersion"].as_u64().unwrap_or(0),
            status["pid"].as_u64().unwrap_or(0)
        ))
    );
    println!(
        "Biblioteca: {} pistas · {} playlists",
        value_or(&status["library"]["tracks"], "0"),
        value_or(&status["library"]["playlists"], "0")
    );
    let playback = &status["playback"];
    if let Some(title) = playback["title"].as_str() {
        let icon = if playback["isPlaying"].as_bool().unwrap_or(false)
            && !playback["isPaused"].as_bool().unwrap_or(false)
        {
            "▶"
        } else {
            "⏸"
        };
        println!(
            "Reproducción: {} {} — {}  {}",
            icon,
            bold(title),
            playback["artist"].as_str().unwrap_or(""),
            fmt_duration(playback["positionMs"].as_u64().unwrap_or(0))
        );
    } else {
        println!("Reproducción: detenido");
    }
    let jobs = status["jobs"].as_array().cloned().unwrap_or_default();
    let active: Vec<_> = jobs
        .iter()
        .filter(|job| !matches!(job["state"].as_str(), Some("done" | "failed" | "cancelled")))
        .collect();
    if !active.is_empty() {
        println!("Trabajos activos: {}", active.len());
        for job in active {
            println!(
                "  {} {} {:.0}% {}",
                job["id"].as_str().unwrap_or(""),
                job["kind"].as_str().unwrap_or(""),
                job["progress"].as_f64().unwrap_or(0.0) * 100.0,
                job["message"].as_str().unwrap_or("")
            );
        }
    }
}

fn print_playback(state: &Value) {
    let title = state["title"].as_str().unwrap_or("");
    if title.is_empty() {
        println!("detenido");
    } else {
        let icon = if state["playing"].as_bool().unwrap_or(false)
            && !state["paused"].as_bool().unwrap_or(false)
        {
            "▶"
        } else {
            "⏸"
        };
        println!(
            "{} {} — {}  {}/{}",
            icon,
            bold(title),
            state["artist"].as_str().unwrap_or(""),
            fmt_duration(state["positionMs"].as_u64().unwrap_or(0)),
            fmt_duration(state["durationMs"].as_u64().unwrap_or(0))
        );
    }
    let queue_len = state["queueLen"].as_u64().unwrap_or(0);
    let queue_index = state["queueIndex"].as_u64().unwrap_or(0);
    let mut details = format!(
        "volumen {:.0}% · aleatorio {} · repetición {}",
        state["volume"].as_f64().unwrap_or(0.0) * 100.0,
        if state["shuffle"].as_bool().unwrap_or(false) {
            "sí"
        } else {
            "no"
        },
        state["loopMode"].as_str().unwrap_or("off")
    );
    if queue_len > 0 {
        details.push_str(&format!(
            " · cola {}/{}",
            (queue_index + 1).min(queue_len),
            queue_len
        ));
    }
    match state["sleepTimerMode"]["kind"].as_str() {
        Some("minutes") => details.push_str(&format!(
            " · sleep {} min",
            state["sleepTimerMode"]["minutes"].as_u64().unwrap_or(0)
        )),
        Some("end_of_track") => details.push_str(" · sleep al terminar la pista"),
        _ => {}
    }
    println!("{details}");
}

fn print_lyrics_summary(lyrics: &Value) {
    println!(
        "Fuente: {} · {} · {} líneas{}",
        lyrics["source"].as_str().unwrap_or("?"),
        if lyrics["isSynced"].as_bool().unwrap_or(false) {
            green("sincronizada")
        } else {
            dim("sin timestamps").to_string()
        },
        lyrics["lines"].as_array().map(Vec::len).unwrap_or(0),
        if lyrics["hasWordTiming"].as_bool().unwrap_or(false) {
            " · karaoke"
        } else {
            ""
        }
    );
}

fn print_analysis(analysis: &Value) {
    let confidence = analysis["moodConfidence"].as_f64().unwrap_or(0.0) * 100.0;
    println!(
        "{} ({}, {:.0}% confianza) · {:.0} BPM · {}",
        bold(analysis["moodLabel"].as_str().unwrap_or("—")),
        analysis["moodSource"].as_str().unwrap_or("dsp"),
        confidence,
        analysis["bpm"].as_f64().unwrap_or(0.0),
        analysis["key"].as_str().unwrap_or("—")
    );
    println!(
        "energía {:.2} · valencia {:.2} · arousal {:.2}{}",
        analysis["energy"].as_f64().unwrap_or(0.0),
        analysis["valence"].as_f64().unwrap_or(0.0),
        analysis["arousal"].as_f64().unwrap_or(0.0),
        if analysis["sampled"].as_bool().unwrap_or(false) {
            " · muestra parcial"
        } else {
            ""
        }
    );
    let embedding = analysis["clapEmbedding"]
        .as_array()
        .map(Vec::len)
        .unwrap_or(0);
    if embedding > 0 {
        println!("embedding CLAP: {embedding}d");
    }
}

fn track_line(track: &Value) -> String {
    let artists = track["artists"]
        .as_array()
        .map(|artists| {
            artists
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();
    format!(
        "{:>6}  {} — {}  {}",
        track["id"].as_i64().unwrap_or(0),
        track["title"].as_str().unwrap_or("?"),
        if artists.is_empty() { "—" } else { &artists },
        dim(&fmt_duration(track["durationMs"].as_u64().unwrap_or(0)))
    )
}

fn fmt_duration(ms: u64) -> String {
    let total_seconds = ms / 1000;
    format!("{}:{:02}", total_seconds / 60, total_seconds % 60)
}

fn value_or(value: &Value, fallback: &str) -> String {
    match value {
        Value::Null => fallback.to_string(),
        Value::String(text) if text.is_empty() => fallback.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => text.clone(),
        other => other.to_string(),
    }
}

fn read_file(path: &std::path::Path) -> Result<String, CliError> {
    std::fs::read_to_string(path)
        .map_err(|err| CliError::Usage(format!("No pude leer {}: {err}", path.display())))
}

fn job_id_of(value: &Value) -> Result<String, CliError> {
    value["jobId"]
        .as_str()
        .map(str::to_string)
        .ok_or_else(|| CliError::Other("La app no devolvió jobId".into()))
}

fn wait_with_progress(agent: &Agent, job_id: &str, json: bool) -> Result<Value, CliError> {
    if json {
        return agent.wait_job(job_id, |_| {});
    }
    let mut last_line = String::new();
    let job = agent.wait_job(job_id, |job| {
        let line = format!(
            "{:.0}% {}",
            job["progress"].as_f64().unwrap_or(0.0) * 100.0,
            job["message"].as_str().unwrap_or("")
        );
        if line != last_line {
            eprint!("\r{line:<70}");
            last_line = line;
        }
    });
    eprintln!();
    job
}

/// Rebuilds an LRC from the API's parsed lines (used by `lyrics export`).
fn lrc_from_lines(lyrics: &Value) -> String {
    let lines = lyrics["lines"].as_array().cloned().unwrap_or_default();
    if lines.is_empty() {
        return lyrics["text"].as_str().unwrap_or("").to_string();
    }
    let mut out = String::new();
    for line in lines {
        let ms = line["timeMs"].as_u64().unwrap_or(0);
        out.push_str(&format!(
            "[{:02}:{:02}.{:02}]{}",
            ms / 60_000,
            (ms / 1000) % 60,
            (ms % 1000) / 10,
            line["text"].as_str().unwrap_or("")
        ));
        out.push('\n');
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn query_values_are_percent_encoded() {
        assert_eq!(api::encode("joseanlog"), "joseanlog");
        assert_eq!(api::encode("La Casa Verde"), "La%20Casa%20Verde");
        assert_eq!(api::encode("canción/ñ"), "canci%C3%B3n%2F%C3%B1");
    }

    #[test]
    fn lrc_export_rebuilds_timestamps() {
        let lyrics = json!({
            "lines": [
                { "timeMs": 14850u64, "text": "Hola" },
                { "timeMs": 61750u64, "text": "Mundo" }
            ]
        });
        assert_eq!(lrc_from_lines(&lyrics), "[00:14.85]Hola\n[01:01.75]Mundo\n");
    }

    #[test]
    fn lrc_export_falls_back_to_plain_text() {
        let lyrics = json!({ "lines": [], "text": "sin timestamps" });
        assert_eq!(lrc_from_lines(&lyrics), "sin timestamps");
    }

    #[test]
    fn cli_parses_the_documented_commands() {
        let cli = Cli::try_parse_from(["ciacco", "status", "--json"]).unwrap();
        assert!(cli.json);
        let cli = Cli::try_parse_from(["ciacco", "control", "seek", "30"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Control {
                command: ControlCommand::Seek { seconds }
            } if (seconds - 30.0).abs() < f64::EPSILON
        ));
        let cli =
            Cli::try_parse_from(["ciacco", "playlist", "create", "Noche", "--tracks", "1,2,3"])
                .unwrap();
        assert!(matches!(
            cli.command,
            Commands::Playlist {
                command: PlaylistCommand::Create { tracks, .. }
            } if tracks == vec![1, 2, 3]
        ));
        assert!(Cli::try_parse_from(["ciacco", "play"]).is_err());
        let cli = Cli::try_parse_from(["ciacco", "control", "shuffle", "on"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Control {
                command: ControlCommand::Shuffle {
                    state: Some(ShuffleState::On)
                }
            }
        ));
        let cli = Cli::try_parse_from(["ciacco", "control", "loop", "one"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Control {
                command: ControlCommand::Loop {
                    mode: Some(LoopArg::One)
                }
            }
        ));
        let cli = Cli::try_parse_from(["ciacco", "control", "sleep", "30"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Control {
                command: ControlCommand::Sleep {
                    spec: SleepSpec::Minutes(30)
                }
            }
        ));
        let cli =
            Cli::try_parse_from(["ciacco", "playlist", "add", "Noche", "--tracks", "4,5"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Playlist {
                command: PlaylistCommand::Add { tracks, .. }
            } if tracks == vec![4, 5]
        ));
        let cli = Cli::try_parse_from([
            "ciacco",
            "plugin",
            "install-catalogue",
            "apple-music",
            "--connect",
        ])
        .unwrap();
        assert!(matches!(
            cli.command,
            Commands::Plugin {
                command: PluginCommand::InstallCatalogue { id, connect: true }
            } if id == "apple-music"
        ));
        let cli = Cli::try_parse_from(["ciacco", "plugin", "connect", "spotify"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Plugin {
                command: PluginCommand::Connect { id }
            } if id == "spotify"
        ));
        let cli = Cli::try_parse_from(["ciacco", "plugin", "disconnect", "spotify"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Plugin {
                command: PluginCommand::Disconnect { id }
            } if id == "spotify"
        ));
        let cli = Cli::try_parse_from(["ciacco", "playlist", "delete", "Noche"]).unwrap();
        assert!(matches!(
            cli.command,
            Commands::Playlist {
                command: PlaylistCommand::Delete { .. }
            }
        ));
        let cli = Cli::try_parse_from(["ciacco", "analysis", "7", "--json"]).unwrap();
        assert!(matches!(cli.command, Commands::Analysis { track_id: 7 }));
        let daemon_cli = Cli::try_parse_from([
            "ciacco",
            "--app-data",
            "/tmp/ciacco-test",
            "daemon",
            "--no-audio",
            "--sync",
        ])
        .unwrap();
        assert_eq!(daemon_cli.app_data, Some(PathBuf::from("/tmp/ciacco-test")));
        assert!(matches!(
            daemon_cli.command,
            Commands::Daemon {
                no_audio: true,
                sync: true
            }
        ));
    }

    #[test]
    fn default_profile_and_playlists_follow_the_desktop_contract() {
        let profile = Path::new("ciacco-profile");
        let explicit = resolve_app_paths(Some(profile));
        assert_eq!(explicit.app_data, profile);
        assert_eq!(explicit.playlists, profile.join("Playlists"));

        let default = resolve_app_paths(None);
        let app_data = ciacco_core::db::default_app_data_dir();
        assert_eq!(default.app_data, app_data);
        assert_eq!(
            default.playlists,
            ciacco_core::db::playlists::default_playlists_dir(&app_data)
        );
    }

    #[test]
    fn headless_oneshot_queries_sqlite_without_audio() {
        struct TempDir(PathBuf);
        impl Drop for TempDir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }

        fn write_test_wav(dir: &Path, name: &str) {
            let sample_rate = 48_000u32;
            let channels = 2u16;
            let path = dir.join(name);
            let num_frames = (sample_rate as f32 * 0.1) as u32;
            let data_size = num_frames * 4;
            let riff_size = 36 + data_size;
            let mut f = std::fs::File::create(&path).unwrap();
            f.write_all(b"RIFF").unwrap();
            f.write_all(&riff_size.to_le_bytes()).unwrap();
            f.write_all(b"WAVE").unwrap();
            f.write_all(b"fmt ").unwrap();
            f.write_all(&16u32.to_le_bytes()).unwrap();
            f.write_all(&1u16.to_le_bytes()).unwrap();
            f.write_all(&channels.to_le_bytes()).unwrap();
            f.write_all(&sample_rate.to_le_bytes()).unwrap();
            f.write_all(&(sample_rate * 4).to_le_bytes()).unwrap();
            f.write_all(&4u16.to_le_bytes()).unwrap();
            f.write_all(&16u16.to_le_bytes()).unwrap();
            f.write_all(b"data").unwrap();
            f.write_all(&data_size.to_le_bytes()).unwrap();
            for i in 0..num_frames {
                let s = (2.0 * std::f32::consts::PI * 440.0 * i as f32 / sample_rate as f32).sin();
                let v = (s * 12_000.0) as i16;
                f.write_all(&v.to_le_bytes()).unwrap();
                f.write_all(&v.to_le_bytes()).unwrap();
            }
        }

        let nanos = std::time::SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = TempDir(std::env::temp_dir().join(format!(
            "ciacco-cli-headless-{}-{nanos}",
            std::process::id()
        )));
        let paths = resolve_app_paths(Some(&root.0.join("app_data")));
        let agent_path = paths.agent_info_path();

        let core = CiaccoCore::boot(
            paths,
            CoreBootConfig {
                enable_audio: false,
                enable_agent_api: false,
                enable_sync: false,
            },
            Arc::new(NullEventSink),
        )
        .expect("boot headless core");
        assert!(!agent_path.exists());

        let music = root.0.join("music");
        std::fs::create_dir_all(&music).unwrap();
        core.db.add_folder(&music.to_string_lossy()).unwrap();
        write_test_wav(&music, "alpha.wav");
        write_test_wav(&music, "beta.wav");

        let (_started, index_job) = headless_index(&core).expect("headless index");
        assert_eq!(index_job["state"], "done");

        let status = headless_status(&core).expect("headless status");
        assert_eq!(status["library"]["tracks"], 2);
        assert_eq!(status["apiVersion"], ciacco_core::agent_api::API_VERSION);

        let search = headless_search(&core, "alpha", 30, 0).expect("headless search");
        assert_eq!(search["total"], 1);
        assert_eq!(search["tracks"][0]["title"], "alpha");
        let alpha_id = search["tracks"][0]["id"].as_i64().unwrap();

        let all = headless_search(&core, "", 30, 0).expect("headless search all");
        assert_eq!(all["total"], 2);
        let beta_id = all["tracks"]
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["id"].as_i64() != Some(alpha_id))
            .unwrap()["id"]
            .as_i64()
            .unwrap();

        let detail = headless_track(&core, alpha_id).expect("headless track");
        assert_eq!(detail["id"], alpha_id);

        let similar = headless_similar(&core, alpha_id, 10).expect("headless similar");
        let items = similar.as_array().unwrap();
        assert_eq!(items.len(), 1);
        assert_eq!(items[0]["track"]["id"], beta_id);

        let created = headless_playlist_create(&core, "Noche", &[alpha_id])
            .expect("headless playlist create");
        assert_eq!(created["name"], "Noche");
        assert_eq!(created["trackPaths"].as_array().map(Vec::len), Some(1));

        let updated =
            headless_playlist_update(&core, "Noche", Some("Tarde"), Some(&[alpha_id, beta_id]))
                .expect("headless playlist update");
        assert_eq!(updated["name"], "Tarde");
        assert_eq!(updated["trackPaths"].as_array().map(Vec::len), Some(2));

        let deduped = headless_playlist_edit(&core, "Tarde", &[beta_id], true)
            .expect("headless playlist add");
        assert_eq!(deduped["trackPaths"].as_array().map(Vec::len), Some(2));

        let removed = headless_playlist_edit(&core, "Tarde", &[alpha_id], false)
            .expect("headless playlist remove");
        assert_eq!(removed["trackPaths"].as_array().map(Vec::len), Some(1));

        let playlists = headless_playlists(&core).expect("headless playlists");
        assert!(playlists["custom"]
            .as_array()
            .is_some_and(|list| list.iter().any(|p| p["name"] == "Tarde")));

        let track = track_by_id(&core.db, alpha_id).expect("load track");
        analyze_track_row(&core, &track, false).expect("headless DSP analyze");
        let hash = core.db.get_audio_hash(alpha_id).unwrap().unwrap();
        let saved = core.db.get_track_analysis(&hash).unwrap().unwrap();
        assert_eq!(saved.mood_source, "dsp");

        let analysis = headless_analysis(&core, alpha_id).expect("headless analysis");
        assert_eq!(analysis["moodSource"], "dsp");

        let deleted = headless_playlist_delete(&core, "Tarde").expect("headless playlist delete");
        assert_eq!(deleted["deleted"], true);
        let playlists = headless_playlists(&core).expect("headless playlists after delete");
        assert!(playlists["custom"]
            .as_array()
            .is_some_and(|list| list.is_empty()));
    }
}
