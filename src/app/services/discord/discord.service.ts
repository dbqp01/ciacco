import { Injectable } from '@angular/core';
import { Subscription } from 'rxjs';
import { DateProxy } from '../../common/io/date-proxy';
import { Logger } from '../../common/logger';
import { SettingsBase } from '../../common/settings/settings.base';
import { PlaybackService } from '../playback/playback.service';
import { TranslatorServiceBase } from '../translator/translator.service.base';
import { IpcProxyBase } from '../../common/io/ipc-proxy.base';
import { TrackModel } from '../track/track-model';
import { ArtworkCacheLookupResult, DiscordArtworkResolver } from './discord-artwork-resolver';
import { DiscordApiCommandType } from './discord-api-command-type';
import { DiscordApiCommand } from './discord-api-command';
import { PresenceArgs } from './presence-args';

@Injectable({ providedIn: 'root' })
export class DiscordService {
    private _subscription: Subscription | undefined;
    private _updatePresenceTimeout: ReturnType<typeof setTimeout> | undefined;
    private _updatePresenceTimeoutMillis: number = 1000;
    private _presenceGeneration: number = 0;

    public constructor(
        private playbackService: PlaybackService,
        private translatorService: TranslatorServiceBase,
        private dateProxy: DateProxy,
        private ipcProxy: IpcProxyBase,
        private settings: SettingsBase,
        private logger: Logger,
        private discordArtworkResolver: DiscordArtworkResolver,
    ) {}

    public get enableDiscordRichPresence(): boolean {
        return this.settings.enableDiscordRichPresence;
    }

    public set enableDiscordRichPresence(v: boolean) {
        this.settings.enableDiscordRichPresence = v;
        this.initialize();
    }

    public initialize(): void {
        if (this.settings.enableDiscordRichPresence) {
            this.addSubscriptions();
            this.updatePresence();
        } else {
            this.removeSubscriptions();
            this.clearPresence();
        }
    }

    private addSubscriptions(): void {
        this.removeSubscriptions();

        this._subscription = new Subscription();

        this._subscription.add(
            this.playbackService.playbackStarted$.subscribe(() => {
                this.updatePresence();
            }),
        );

        this._subscription.add(
            this.playbackService.playbackPaused$.subscribe(() => {
                this.updatePresence();
            }),
        );

        this._subscription.add(
            this.playbackService.playbackResumed$.subscribe(() => {
                this.updatePresence();
            }),
        );

        this._subscription.add(
            this.playbackService.playbackStopped$.subscribe(() => {
                this.clearPresence();
            }),
        );

        this._subscription.add(
            this.playbackService.playbackSkipped$.subscribe(() => {
                this.updatePresence();
            }),
        );
    }

    private removeSubscriptions(): void {
        this._presenceGeneration++;

        if (this._subscription) {
            this._subscription.unsubscribe();
            this._subscription = undefined;
        }
    }

    private calculateElapsedTimeInMilliseconds(): number {
        return this.playbackService.progress.progressSeconds * 1000;
    }

    private clearUpdatePresenceTimeout(): void {
        if (this._updatePresenceTimeout) {
            clearTimeout(this._updatePresenceTimeout);
            this._updatePresenceTimeout = undefined;
        }
    }

    private clearPresence(): void {
        this._presenceGeneration++;
        this.clearUpdatePresenceTimeout();
        this.ipcProxy.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.ClearPresence, undefined));
    }

    private updatePresence(): void {
        this._presenceGeneration++;
        this.clearUpdatePresenceTimeout();

        this._updatePresenceTimeout = setTimeout(() => {
            this._updatePresenceTimeout = undefined;
            const generation: number = ++this._presenceGeneration;
            const track: TrackModel | undefined = this.playbackService.currentTrack;

            if (track == undefined) {
                this.logger.info(`No currentTrack was found. Not setting Discord Rich Presence.`, 'DiscordService', 'updatePresence');
                return;
            }

            const shouldResolveArtwork: boolean = this.settings.enableDiscordRichPresence;
            let largeImageKey: string = 'icon';
            let shouldFetchAsync: boolean = false;

            if (shouldResolveArtwork) {
                const cacheLookup: ArtworkCacheLookupResult = this.discordArtworkResolver.lookupCache(track);

                if (cacheLookup.hit) {
                    if (cacheLookup.url != undefined) {
                        largeImageKey = cacheLookup.url;
                    }
                } else {
                    shouldFetchAsync = true;
                }
            }

            const args: PresenceArgs = this.buildPresenceArgs(track, largeImageKey);
            this.ipcProxy.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args));

            if (shouldFetchAsync) {
                void this.resolveAndApplyCoverAsync(track, generation);
            }
        }, this._updatePresenceTimeoutMillis);
    }

    private async resolveAndApplyCoverAsync(track: TrackModel, generation: number): Promise<void> {
        try {
            const trackPath: string = track.path;
            const resolvedUrl: string | undefined = await this.discordArtworkResolver.resolveArtworkUrlAsync(track);

            if (resolvedUrl == undefined) {
                return;
            }

            const currentTrack: TrackModel | undefined = this.playbackService.currentTrack;

            if (
                generation !== this._presenceGeneration ||
                !this.settings.enableDiscordRichPresence ||
                currentTrack == undefined ||
                currentTrack.path !== trackPath
            ) {
                return;
            }

            const args: PresenceArgs = this.buildPresenceArgs(currentTrack, resolvedUrl);
            this.ipcProxy.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args));
        } catch (e: unknown) {
            this.logger.warn(`Failed to apply Discord artwork: ${String(e)}`, 'DiscordService', 'resolveAndApplyCoverAsync');
        }
    }

    private buildPresenceArgs(track: TrackModel, largeImageKey: string): PresenceArgs {
        let smallImageKey: string = 'pause';
        let smallImageText: string = this.translatorService.get('paused');
        const rawAlbumTitle: string = track.rawAlbumTitle;
        const largeImageText: string = rawAlbumTitle.length > 0 ? rawAlbumTitle : this.translatorService.get('playing-with-dopamine');
        let startTime: number = 0;
        let endTime: number = 0;
        let shouldSendTimestamps: boolean = false;

        if (this.playbackService.canPause) {
            const now: number = this.dateProxy.now();
            startTime = now - this.calculateElapsedTimeInMilliseconds();

            if (this.playbackService.progress.totalSeconds > 0) {
                const playbackSpeed: number = this.playbackService.playbackSpeed > 0 ? this.playbackService.playbackSpeed : 1;
                endTime = now + Math.round(this.playbackService.progress.timeRemainingInMilliSeconds / playbackSpeed);
            }

            shouldSendTimestamps = true;
            smallImageKey = 'play';
            smallImageText = this.translatorService.get('playing');
        }

        return {
            title: track.title,
            artists: track.artists,
            smallImageKey: smallImageKey,
            smallImageText: smallImageText,
            largeImageKey: largeImageKey,
            largeImageText: largeImageText,
            shouldSendTimestamps: shouldSendTimestamps,
            startTime: startTime,
            endTime: endTime,
            type: 2,
            statusDisplayType: 2,
        };
    }
}
