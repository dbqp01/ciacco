import {
    ChangeDetectorRef,
    Component,
    ElementRef,
    Input,
    NgZone,
    OnChanges,
    OnDestroy,
    OnInit,
    QueryList,
    SimpleChanges,
    ViewChildren,
    ViewEncapsulation,
} from '@angular/core';
import { Subscription } from 'rxjs';
import { SettingsBase } from '../../../../../common/settings/settings.base';
import { LyricsModel } from '../../../../../services/lyrics/lyrics-model';
import { PlaybackService } from '../../../../../services/playback/playback.service';
import { RichLyricsCalculator } from './rich-lyrics-calculator';

@Component({
    selector: 'app-rich-lyrics',
    host: { style: 'display: block; width: 100%; height: 100%;' },
    templateUrl: './rich-lyrics.component.html',
    styleUrls: ['./rich-lyrics.component.scss'],
    encapsulation: ViewEncapsulation.None,
})
export class RichLyricsComponent implements OnInit, OnChanges, OnDestroy {
    @Input() public lyrics!: LyricsModel;
    @ViewChildren('lyricLine') private lyricLineElements?: QueryList<ElementRef<HTMLElement>>;

    public activeIndex: number = 0;
    public fontSizeVmin: number = 3;

    private calculator: RichLyricsCalculator = new RichLyricsCalculator();
    private lyricInterval: ReturnType<typeof setInterval> | undefined;
    private percentRafId: number | undefined;
    private lastPercentFrameTime: number = 0;
    private lastRenderedPercentage: number = -1;
    private userScrollUntil: number = 0;
    private subscription: Subscription = new Subscription();

    public constructor(
        private playbackService: PlaybackService,
        private cd: ChangeDetectorRef,
        private settings: SettingsBase,
        private ngZone: NgZone,
    ) {}

    public get lines(): string[] {
        return this.lyrics?.textLines ?? [];
    }

    public get percentage(): string {
        return String(this.calculator.percentage);
    }

    public get hasEndTimes(): boolean {
        return this.lyrics?.endTimeStamps != undefined && this.lyrics.endTimeStamps.length > 0;
    }

    public get canSeek(): boolean {
        return this.lyrics?.startTimeStamps != undefined && this.lyrics.startTimeStamps.length > 0;
    }

    public ngOnInit(): void {
        this.subscription.add(
            this.playbackService.playbackSkipped$.subscribe(() => {
                this.calculator.reset();
                this.syncLyricPosition(true);
            }),
        );

        this.subscription.add(
            this.playbackService.playbackStarted$.subscribe(() => {
                this.calculator.reset();
                this.syncLyricPosition(true);
            }),
        );
    }

    public ngOnChanges(changes: SimpleChanges): void {
        if (changes['lyrics']) {
            this.stopTimers();
            this.calculator.reset();
            this.activeIndex = 0;
            this.lastRenderedPercentage = -1;
            this.userScrollUntil = 0;
            this.fontSizeVmin = (this.settings.richLyricsFontSize || 2) * 1.5;
            this.syncLyricPosition(true);
            this.startTimers();
        }
    }

    public ngOnDestroy(): void {
        this.stopTimers();
        this.subscription.unsubscribe();
    }

    public trackByIndex(index: number): number {
        return index;
    }

    public onUserWheel(): void {
        this.userScrollUntil = Date.now() + 3000;
    }

    public async seekToLineAsync(index: number): Promise<void> {
        const startTime = this.lyrics?.startTimeStamps?.[index];
        const totalSeconds = this.playbackService.getCurrentProgress()?.totalSeconds ?? 0;

        if (startTime == undefined || totalSeconds <= 0) {
            return;
        }

        this.userScrollUntil = 0;
        const fraction = Math.min(Math.max(startTime / totalSeconds, 0), 0.999);
        await this.playbackService.skipByFractionOfTotalSecondsAsync(fraction);
        this.calculator.reset();
        this.syncLyricPosition(true);
    }

    private startTimers(): void {
        if (this.lyrics == undefined) {
            return;
        }

        // Run outside Angular so idle ticks trigger zero change detection
        this.ngZone.runOutsideAngular(() => {
            this.lyricInterval = setInterval(() => {
                this.syncLyricPosition(false);
            }, 200);

            if (this.hasEndTimes && typeof requestAnimationFrame === 'function') {
                const tickPercent = (timestamp: number): void => {
                    if (this.lyrics == undefined || !this.hasEndTimes) {
                        this.percentRafId = undefined;
                        return;
                    }

                    if (timestamp - this.lastPercentFrameTime >= 33) {
                        this.lastPercentFrameTime = timestamp;
                        const currentTime = this.playbackService.getCurrentProgress().progressSeconds;
                        this.calculator.calculatePercentage(this.lyrics, currentTime);
                        const rounded = Math.round(this.calculator.percentage);

                        if (rounded !== this.lastRenderedPercentage) {
                            this.lastRenderedPercentage = rounded;
                            this.cd.detectChanges();
                        }
                    }

                    this.percentRafId = requestAnimationFrame(tickPercent);
                };

                this.percentRafId = requestAnimationFrame(tickPercent);
            }
        });
    }

    private syncLyricPosition(forceUpdate: boolean): void {
        if (this.lyrics == undefined) {
            return;
        }

        const currentTime = this.playbackService.getCurrentProgress().progressSeconds;
        const currentStart = this.lyrics.startTimeStamps?.[this.calculator.currentIndex];
        if (currentStart != undefined && currentTime < currentStart) {
            this.calculator.reset();
        }

        this.calculator.updateCurrentLyric(this.lyrics, currentTime);
        const nextIndex = this.calculator.currentIndex;

        if (forceUpdate || nextIndex !== this.activeIndex) {
            this.activeIndex = nextIndex;
            this.cd.detectChanges();
            this.scrollToActiveLine();
        }
    }

    private scrollToActiveLine(): void {
        if (Date.now() < this.userScrollUntil) {
            return;
        }

        const target = this.lyricLineElements?.get(this.activeIndex)?.nativeElement;
        if (target == undefined || typeof target.scrollIntoView !== 'function') {
            return;
        }

        const prefersReducedMotion =
            typeof window !== 'undefined' &&
            typeof window.matchMedia === 'function' &&
            window.matchMedia('(prefers-reduced-motion: reduce)').matches;

        target.scrollIntoView({
            behavior: prefersReducedMotion ? 'auto' : 'smooth',
            block: 'center',
        });
    }

    private stopTimers(): void {
        if (this.lyricInterval != undefined) {
            clearInterval(this.lyricInterval);
            this.lyricInterval = undefined;
        }

        if (this.percentRafId != undefined && typeof cancelAnimationFrame === 'function') {
            cancelAnimationFrame(this.percentRafId);
            this.percentRafId = undefined;
        }
    }
}
