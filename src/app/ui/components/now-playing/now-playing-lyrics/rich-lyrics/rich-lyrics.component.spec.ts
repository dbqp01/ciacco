import { ChangeDetectorRef, NgZone } from '@angular/core';
import { Subject } from 'rxjs';
import { SettingsBase } from '../../../../../common/settings/settings.base';
import { LyricsModel } from '../../../../../services/lyrics/lyrics-model';
import { PlaybackService } from '../../../../../services/playback/playback.service';
import { RichLyricsComponent } from './rich-lyrics.component';

describe('RichLyricsComponent', () => {
    function createComponent(progressSeconds: number = 0, totalSeconds: number = 200): {
        component: RichLyricsComponent;
        changeDetector: { detectChanges: jest.Mock };
        playbackService: {
            getCurrentProgress: jest.Mock;
            skipByFractionOfTotalSecondsAsync: jest.Mock;
            playbackSkipped$: Subject<void>;
            playbackStarted$: Subject<void>;
        };
    } {
        const changeDetector = { detectChanges: jest.fn() };
        const playbackService = {
            getCurrentProgress: jest.fn().mockReturnValue({ progressSeconds, totalSeconds }),
            skipByFractionOfTotalSecondsAsync: jest.fn().mockResolvedValue(undefined),
            playbackSkipped$: new Subject<void>(),
            playbackStarted$: new Subject<void>(),
        };
        const ngZone = { runOutsideAngular: (fn: () => void) => fn() } as unknown as NgZone;
        const settings = { richLyricsFontSize: 2 } as SettingsBase;

        const component = new RichLyricsComponent(
            playbackService as unknown as PlaybackService,
            changeDetector as unknown as ChangeDetectorRef,
            settings,
            ngZone,
        );

        return { component, changeDetector, playbackService };
    }

    it('should update activeIndex only when the lyric line changes and support seeking', async () => {
        const { component, changeDetector, playbackService } = createComponent(5, 200);
        component.lyrics = {
            textLines: ['Line 0', 'Line 1', 'Line 2'],
            startTimeStamps: [0, 10, 20],
        } as LyricsModel;

        component.ngOnChanges({ lyrics: { currentValue: component.lyrics, previousValue: undefined, firstChange: true, isFirstChange: () => true } });
        expect(component.activeIndex).toBe(0);
        expect(changeDetector.detectChanges).toHaveBeenCalledTimes(1);

        // Same line: should not trigger extra change detection
        (component as unknown as { syncLyricPosition: (force: boolean) => void }).syncLyricPosition(false);
        expect(changeDetector.detectChanges).toHaveBeenCalledTimes(1);

        // Advance to line 1
        playbackService.getCurrentProgress.mockReturnValue({ progressSeconds: 12, totalSeconds: 200 });
        (component as unknown as { syncLyricPosition: (force: boolean) => void }).syncLyricPosition(false);
        expect(component.activeIndex).toBe(1);
        expect(changeDetector.detectChanges).toHaveBeenCalledTimes(2);

        // Seek to line 2
        await component.seekToLineAsync(2);
        expect(playbackService.skipByFractionOfTotalSecondsAsync).toHaveBeenCalledWith(20 / 200);

        component.ngOnDestroy();
    });
});
