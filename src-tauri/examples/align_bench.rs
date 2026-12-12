//! Opt-in benchmark for the on-device lyric levels (and the Smart cascade) on
//! a real track.
//! cargo run --example align_bench -- <audio> <reference|-> <lite|basic|medium|auto> <out.lrc>

use dafhi_lib::integrations::local_align::{
    align_track, effective_model_file_for_plan, ensure_runtime, ensure_whisper, whisper_available,
    AlignOutput,
};
use dafhi_lib::integrations::lyrics::parse_lrc;
use dafhi_lib::models::{LocalSyncPlan, Track};
use std::path::PathBuf;
use std::time::Instant;

fn main() {
    let mut args = std::env::args().skip(1);
    let audio = args.next().expect("audio path");
    let reference_arg = args.next().expect("reference path or -");
    let plan = match args.next().expect("plan").as_str() {
        "lite" => LocalSyncPlan::Lite,
        "basic" => LocalSyncPlan::Basic,
        "medium" => LocalSyncPlan::Medium,
        "auto" => LocalSyncPlan::Auto,
        other => panic!("unknown plan: {other}"),
    };
    let output_path = PathBuf::from(args.next().expect("output path"));
    let raw = if reference_arg == "-" {
        String::new()
    } else {
        std::fs::read_to_string(&reference_arg).expect("reference lyrics")
    };
    let app_data = PathBuf::from(std::env::var("APPDATA").expect("APPDATA")).join("Ciacco");

    let runtime = tokio::runtime::Runtime::new().expect("tokio runtime");
    let track = Track {
        path: audio,
        ..Track::default()
    };
    // Like the app: a line-synced reference goes as clean text plus its lines,
    // so Lite can window the audio around the known line starts.
    let parsed = parse_lrc(&raw);
    let (reference, timed_lines) = if parsed.is_empty() {
        (raw, Vec::new())
    } else {
        (
            parsed
                .iter()
                .map(|line| line.text.as_str())
                .collect::<Vec<_>>()
                .join("\n"),
            parsed,
        )
    };

    let run_plan = |plan: LocalSyncPlan| -> Result<AlignOutput, String> {
        let root = runtime.block_on(ensure_runtime(&app_data))?;
        let whisper = if plan == LocalSyncPlan::Lite {
            None
        } else {
            Some(runtime.block_on(ensure_whisper(&app_data, plan, ""))?)
        };
        let model_file = effective_model_file_for_plan(plan, "", whisper.as_deref());
        align_track(
            &track,
            &reference,
            &timed_lines,
            &root,
            whisper.as_deref(),
            &model_file,
            plan,
            true,
        )
    };

    let started = Instant::now();
    let result = (|| -> Result<(LocalSyncPlan, AlignOutput), String> {
        if plan != LocalSyncPlan::Auto {
            return Ok((plan, run_plan(plan)?));
        }
        if !reference.trim().is_empty() {
            // Like the app: an installed Whisper engine adds its timing pass;
            // otherwise Smart stays on wav2vec2 and downloads nothing.
            let align_plan = [LocalSyncPlan::Medium, LocalSyncPlan::Basic]
                .into_iter()
                .find(|candidate| whisper_available(&app_data, *candidate, ""))
                .unwrap_or(LocalSyncPlan::Lite);
            return Ok((align_plan, run_plan(align_plan)?));
        }
        match run_plan(LocalSyncPlan::Medium) {
            Ok(output) => Ok((LocalSyncPlan::Medium, output)),
            Err(_) => Ok((LocalSyncPlan::Basic, run_plan(LocalSyncPlan::Basic)?)),
        }
    })();

    match result {
        Ok((used_plan, output)) => {
            std::fs::write(&output_path, &output.lrc).expect("write lrc");
            println!(
                "plan={:?} used={:?} elapsed={:.1}s quality={:?} created={} lines={} out={}",
                plan,
                used_plan,
                started.elapsed().as_secs_f32(),
                output.quality,
                output.created_lyrics,
                output.lrc.lines().count(),
                output_path.display()
            );
        }
        Err(error) => {
            eprintln!(
                "plan={:?} failed after {:.1}s: {error}",
                plan,
                started.elapsed().as_secs_f32()
            );
            std::process::exit(1);
        }
    }
}
