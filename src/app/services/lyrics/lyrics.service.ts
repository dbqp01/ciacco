import { Injectable } from '@angular/core';
import { Subscription } from 'rxjs';
import { TrackModel } from '../track/track-model';
import { EmbeddedLyricsGetter } from './embedded-lyrics-getter';
import { LrcLyricsGetter } from './lrc-lyrics-getter';
import { OnlineLyricsGetter } from './online-lyrics-getter';
import { StringUtils } from '../../common/utils/string-utils';
import { SettingsBase } from '../../common/settings/settings.base';
import { LyricsModel } from './lyrics-model';
import { Logger } from '../../common/logger';
import { LyricsServiceBase } from './lyrics.service.base';
import { SrtLyricsGetter } from './srt-lyrics-getter';
import { ILyricsGetter } from './i-lyrics-getter';
import { PlaybackService } from '../playback/playback.service';
import { PromiseUtils } from '../../common/utils/promise-utils';

@Injectable()
export class LyricsService implements LyricsServiceBase {
    private static readonly prefetchDelayMs: number = 1500;

    private isInitialized: boolean = false;
    private subscription: Subscription = new Subscription();
    private prefetchTimer: ReturnType<typeof setTimeout> | undefined;
    private prefetchedTrackPaths: Set<string> = new Set<string>();
    private inFlightPrefetch: { path: string; promise: Promise<LyricsModel> } | undefined;

    public constructor(
        private embeddedLyricsGetter: EmbeddedLyricsGetter,
        private lrcLyricsGetter: LrcLyricsGetter,
        private srtLyricsGetter: SrtLyricsGetter,
        private onlineLyricsGetter: OnlineLyricsGetter,
        private settings: SettingsBase,
        private logger: Logger,
        private playbackService: PlaybackService,
    ) {}

    private cachedOnlineLyrics: LyricsModel | undefined;

    public initialize(): void {
        if (this.isInitialized) {
            return;
        }

        this.isInitialized = true;
        this.subscription.add(
            this.playbackService.playbackStarted$.subscribe((playbackStarted) => {
                this.schedulePrefetch(playbackStarted.currentTrack);
            }),
        );
    }

    public async getLyricsAsync(track: TrackModel): Promise<LyricsModel> {
        const localLyrics = await this.tryGetLocalLyricsAsync(track);

        if (!StringUtils.isNullOrWhiteSpace(localLyrics.plainText)) {
            return localLyrics;
        }

        if (
            this.cachedOnlineLyrics !== undefined &&
            this.cachedOnlineLyrics.track !== undefined &&
            track !== undefined &&
            this.cachedOnlineLyrics.track.path === track.path
        ) {
            return this.cachedOnlineLyrics;
        }

        if (this.settings.downloadLyricsOnline) {
            if (track !== undefined && !StringUtils.isNullOrWhiteSpace(track.path)) {
                this.prefetchedTrackPaths.add(track.path);
            }

            if (track !== undefined && this.inFlightPrefetch !== undefined && this.inFlightPrefetch.path === track.path) {
                const prefetched = await this.inFlightPrefetch.promise;

                if (!StringUtils.isNullOrWhiteSpace(prefetched.plainText)) {
                    this.cachedOnlineLyrics = prefetched;

                    return prefetched;
                }

                const fallbackLyrics = await this.tryGetOnlineLyricsAsync(track, true);
                this.cachedOnlineLyrics = fallbackLyrics;

                return fallbackLyrics;
            }

            const onlineLyrics = await this.tryGetLyricsAsync(track, this.onlineLyricsGetter, 'online');
            this.cachedOnlineLyrics = onlineLyrics;

            return onlineLyrics;
        }

        return LyricsModel.empty(track);
    }

    private schedulePrefetch(track: TrackModel | undefined): void {
        if (this.prefetchTimer !== undefined) {
            clearTimeout(this.prefetchTimer);
            this.prefetchTimer = undefined;
        }

        if (
            track == undefined ||
            !this.settings.downloadLyricsOnline ||
            StringUtils.isNullOrWhiteSpace(track.path) ||
            this.prefetchedTrackPaths.has(track.path)
        ) {
            return;
        }

        this.prefetchTimer = setTimeout(() => {
            this.prefetchTimer = undefined;
            PromiseUtils.noAwait(this.prefetchLyricsAsync(track));
        }, LyricsService.prefetchDelayMs);
    }

    private async prefetchLyricsAsync(track: TrackModel): Promise<void> {
        if (!this.settings.downloadLyricsOnline || this.prefetchedTrackPaths.has(track.path)) {
            return;
        }

        const localLyrics = await this.tryGetLocalLyricsAsync(track);

        if (!StringUtils.isNullOrWhiteSpace(localLyrics.plainText)) {
            this.prefetchedTrackPaths.add(track.path);

            return;
        }

        this.prefetchedTrackPaths.add(track.path);
        const promise = this.tryPrefetchLrcLibAsync(track);
        this.inFlightPrefetch = { path: track.path, promise };

        try {
            const lyrics = await promise;

            if (!StringUtils.isNullOrWhiteSpace(lyrics.plainText)) {
                this.cachedOnlineLyrics = lyrics;
            }
        } finally {
            if (this.inFlightPrefetch?.promise === promise) {
                this.inFlightPrefetch = undefined;
            }
        }
    }

    private async tryGetLocalLyricsAsync(track: TrackModel): Promise<LyricsModel> {
        if (this.settings.showRichLyrics) {
            const srtLyrics = await this.tryGetLyricsAsync(track, this.srtLyricsGetter, 'SRT');

            if (!StringUtils.isNullOrWhiteSpace(srtLyrics.plainText)) {
                return srtLyrics;
            }

            const lrcLyrics = await this.tryGetLyricsAsync(track, this.lrcLyricsGetter, 'LRC');

            if (!StringUtils.isNullOrWhiteSpace(lrcLyrics.plainText)) {
                return lrcLyrics;
            }
        }

        const embeddedLyrics = await this.tryGetLyricsAsync(track, this.embeddedLyricsGetter, 'embedded');

        if (!StringUtils.isNullOrWhiteSpace(embeddedLyrics.plainText)) {
            return embeddedLyrics;
        }

        return LyricsModel.empty(track);
    }

    private async tryPrefetchLrcLibAsync(track: TrackModel): Promise<LyricsModel> {
        try {
            return (await this.onlineLyricsGetter.prefetchLrcLibLyricsAsync(track)) ?? LyricsModel.empty(track);
        } catch (e: unknown) {
            this.logger.error(e, 'Could not prefetch LRCLIB lyrics', 'LyricsService', 'prefetchLyricsAsync');

            return LyricsModel.empty(track);
        }
    }

    private async tryGetOnlineLyricsAsync(track: TrackModel, skipLrcLib: boolean): Promise<LyricsModel> {
        try {
            return (await this.onlineLyricsGetter.getLyricsAsync(track, skipLrcLib)) ?? LyricsModel.empty(track);
        } catch (e: unknown) {
            this.logger.error(e, 'Could not get online lyrics', 'LyricsService', 'getLyricsAsync');

            return LyricsModel.empty(track);
        }
    }

    private async tryGetLyricsAsync(track: TrackModel, getter: ILyricsGetter, source: string): Promise<LyricsModel> {
        try {
            return (await getter.getLyricsAsync(track)) ?? LyricsModel.empty(track);
        } catch (e: unknown) {
            this.logger.error(e, `Could not get ${source} lyrics`, 'LyricsService', 'getLyricsAsync');

            return LyricsModel.empty(track);
        }
    }
}
