import { Observable, Subject } from 'rxjs';
import { IMock, It, Mock, Times } from 'typemoq';
import { DateTime } from '../../common/date-time';
import { DateProxy } from '../../common/io/date-proxy';
import { Logger } from '../../common/logger';
import { SettingsBase } from '../../common/settings/settings.base';
import { PlaybackProgress } from '../playback/playback-progress';
import { PlaybackStarted } from '../playback/playback-started';
import { TrackModel } from '../track/track-model';
import { DiscordService } from './discord.service';
import { PlaybackService } from '../playback/playback.service';
import { TranslatorServiceBase } from '../translator/translator.service.base';
import { Track } from '../../data/entities/track';
import { IpcProxyBase } from '../../common/io/ipc-proxy.base';
import { DiscordApiCommand } from './discord-api-command';
import { DiscordApiCommandType } from './discord-api-command-type';
import { DiscordArtworkResolver } from './discord-artwork-resolver';
import { PresenceArgs } from './presence-args';
import { SettingsMock } from '../../testing/settings-mock';

describe('DiscordService', () => {
    let playbackServiceMock: IMock<PlaybackService>;
    let dateTimeMock: IMock<DateTime>;
    let translatorServiceMock: IMock<TranslatorServiceBase>;
    let dateProxyMock: IMock<DateProxy>;
    let ipcProxyMock: IMock<IpcProxyBase>;
    let settingsMock: SettingsMock;
    let loggerMock: IMock<Logger>;
    let discordArtworkResolverMock: IMock<DiscordArtworkResolver>;

    let playbackServicePlaybackStartedMock: Subject<PlaybackStarted>;
    let playbackServicePlaybackStoppedMock: Subject<void>;
    let playbackServicePlaybackPausedMock: Subject<void>;
    let playbackServicePlaybackResumedMock: Subject<void>;
    let playbackServicePlaybackSkippedMock: Subject<void>;

    let track: Track;
    let trackModel: TrackModel;

    beforeEach(() => {
        playbackServiceMock = Mock.ofType<PlaybackService>();
        dateTimeMock = Mock.ofType<DateTime>();
        translatorServiceMock = Mock.ofType<TranslatorServiceBase>();
        dateProxyMock = Mock.ofType<DateProxy>();
        ipcProxyMock = Mock.ofType<IpcProxyBase>();
        settingsMock = new SettingsMock();
        loggerMock = Mock.ofType<Logger>();
        discordArtworkResolverMock = Mock.ofType<DiscordArtworkResolver>();

        discordArtworkResolverMock.setup((x) => x.lookupCache(It.isAny())).returns(() => ({ hit: false, url: undefined }));
        discordArtworkResolverMock.setup((x) => x.resolveArtworkUrlAsync(It.isAny())).returns(() => Promise.resolve(undefined));

        translatorServiceMock.setup((x) => x.get('playing')).returns(() => 'Playing');
        translatorServiceMock.setup((x) => x.get('paused')).returns(() => 'Paused');
        translatorServiceMock.setup((x) => x.get('playing-with-dopamine')).returns(() => 'Playing with Dopamine');

        track = new Track('path');
        track.trackTitle = 'title';
        track.artists = ';artist1;;artist2';
        trackModel = new TrackModel(track, dateTimeMock.object, translatorServiceMock.object, '');
        track.duration = 200000;

        dateProxyMock.setup((x) => x.now()).returns(() => 5000);
    });

    afterEach(() => {
        jest.useRealTimers();
    });

    function setUpPlaybackServiceMock(
        isPlaying: boolean,
        canPause: boolean,
        progress: PlaybackProgress = new PlaybackProgress(2, 120),
        playbackSpeed: number = 1,
        getCurrentTrack: () => TrackModel = () => trackModel,
    ): void {
        playbackServicePlaybackStartedMock = new Subject();
        const playbackServicePlaybackStartedMock$: Observable<PlaybackStarted> = playbackServicePlaybackStartedMock.asObservable();
        playbackServiceMock.setup((x) => x.playbackStarted$).returns(() => playbackServicePlaybackStartedMock$);

        playbackServicePlaybackStoppedMock = new Subject();
        const playbackServicePlaybackStoppedMock$: Observable<void> = playbackServicePlaybackStoppedMock.asObservable();
        playbackServiceMock.setup((x) => x.playbackStopped$).returns(() => playbackServicePlaybackStoppedMock$);

        playbackServicePlaybackPausedMock = new Subject();
        const playbackServicePlaybackPausedMock$: Observable<void> = playbackServicePlaybackPausedMock.asObservable();
        playbackServiceMock.setup((x) => x.playbackPaused$).returns(() => playbackServicePlaybackPausedMock$);

        playbackServicePlaybackResumedMock = new Subject();
        const playbackServicePlaybackResumedMock$: Observable<void> = playbackServicePlaybackResumedMock.asObservable();
        playbackServiceMock.setup((x) => x.playbackResumed$).returns(() => playbackServicePlaybackResumedMock$);

        playbackServicePlaybackSkippedMock = new Subject();
        const playbackServicePlaybackSkippedMock$: Observable<void> = playbackServicePlaybackSkippedMock.asObservable();
        playbackServiceMock.setup((x) => x.playbackSkipped$).returns(() => playbackServicePlaybackSkippedMock$);

        playbackServiceMock.setup((x) => x.currentTrack).returns(getCurrentTrack);

        playbackServiceMock.setup((x) => x.progress).returns(() => progress);

        playbackServiceMock.setup((x) => x.isPlaying).returns(() => isPlaying);
        playbackServiceMock.setup((x) => x.canPause).returns(() => canPause);
        playbackServiceMock.setup((x) => x.playbackSpeed).returns(() => playbackSpeed);
    }

    function createDiscordService(): DiscordService {
        return new DiscordService(
            playbackServiceMock.object,
            translatorServiceMock.object,
            dateProxyMock.object,
            ipcProxyMock.object,
            settingsMock,
            loggerMock.object,
            discordArtworkResolverMock.object,
        );
    }

    describe('constructor', () => {
        it('should create', () => {
            // Act
            const service: DiscordService = createDiscordService();

            // Assert
            expect(service).toBeDefined();
        });
    });

    describe('initialize', () => {
        it('should clear Discord presence if Discord Rich Presence is disabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = false;

            const service: DiscordService = createDiscordService();

            // Act
            service.initialize();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.ClearPresence, undefined)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Playing" if a track is already playing and Discord Rich Presence is enabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;

            setUpPlaybackServiceMock(true, true);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.initialize();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Playing" after a track starts playing and Discord Rich Presence is enabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;

            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackStartedMock.next(new PlaybackStarted(trackModel, false));
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Paused" after a track is paused and Discord Rich Presence is enabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;

            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'pause',
                smallImageText: 'Paused',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: false,
                startTime: 0,
                endTime: 0,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackPausedMock.next();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Playing" after a track is resumed and Discord Rich Presence is enabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;

            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackResumedMock.next();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Playing" after a track is skipped and Discord Rich Presence is enabled and playbackService can pause', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;

            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackSkippedMock.next();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Paused" after a track is skipped and Discord Rich Presence is enabled and playbackService cannot pause', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;

            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'pause',
                smallImageText: 'Paused',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: false,
                startTime: 0,
                endTime: 0,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackSkippedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should clear Discord presence after a track is stopped and Discord Rich Presence is enabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;

            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackStoppedMock.next();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.ClearPresence, undefined)),
                Times.once(),
            );
        });

        it('should not set Discord presence after a track starts playing and Discord Rich Presence is disabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = false;

            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            jest.useFakeTimers();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackStartedMock.next(
                new PlaybackStarted(new TrackModel(new Track('Path1'), dateTimeMock.object, translatorServiceMock.object, ''), false),
            );

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });

        it('should not set Discord presence to "Paused" after a track is paused and Discord Rich Presence is disabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = false;

            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            jest.useFakeTimers();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackPausedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });

        it('should not set Discord presence to "Playing" after a track is resumed and Discord Rich Presence is disabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = false;

            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            jest.useFakeTimers();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackResumedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });

        it('should not set Discord presence to "Playing" after a track is skipped and Discord Rich Presence is disabled and playbackService can pause', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = false;

            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            jest.useFakeTimers();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackSkippedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });

        it('should not set Discord presence to "Playing" after a track is skipped and Discord Rich Presence is disabled and playbackService cannot pause', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = false;

            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            jest.useFakeTimers();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackSkippedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });

        it('should not clear Discord presence after a track is stopped and Discord Rich Presence is disabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = false;

            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            // Act
            service.initialize();
            ipcProxyMock.reset();

            playbackServicePlaybackStoppedMock.next();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });
    });

    describe('enableDiscordRichPresence', () => {
        it('should clear Discord presence if enableRichPresence is false', () => {
            // Arrange
            const service: DiscordService = createDiscordService();

            // Act
            service.enableDiscordRichPresence = false;

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.ClearPresence, undefined)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Playing" if a track is already playing and enableRichPresence is true', () => {
            // Arrange
            setUpPlaybackServiceMock(true, true);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = true;

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Playing" after a track starts playing and enableRichPresence is true', () => {
            // Arrange
            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = true;
            ipcProxyMock.reset();

            playbackServicePlaybackStartedMock.next(new PlaybackStarted(trackModel, false));

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Paused" after a track is paused and enableRichPresence is true', () => {
            // Arrange
            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'pause',
                smallImageText: 'Paused',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: false,
                startTime: 0,
                endTime: 0,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = true;
            ipcProxyMock.reset();

            playbackServicePlaybackPausedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Playing" after a track is resumed and enableRichPresence is true', () => {
            // Arrange
            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = true;
            ipcProxyMock.reset();

            playbackServicePlaybackResumedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Playing" after a track is skipped and enableRichPresence is true and playbackService can pause', () => {
            // Arrange
            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = true;
            ipcProxyMock.reset();

            playbackServicePlaybackSkippedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set Discord presence to "Paused" after a track is skipped and enableRichPresence is true and playbackService cannot pause', () => {
            // Arrange
            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'pause',
                smallImageText: 'Paused',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: false,
                startTime: 0,
                endTime: 0,
                type: 2,
                statusDisplayType: 2,
            };

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = true;
            ipcProxyMock.reset();

            playbackServicePlaybackSkippedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should clear Discord presence after a track is stopped and enableRichPresence is true', () => {
            // Arrange
            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            // Act
            service.enableDiscordRichPresence = true;
            ipcProxyMock.reset();

            playbackServicePlaybackStoppedMock.next();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.ClearPresence, undefined)),
                Times.once(),
            );
        });

        it('should not set Discord presence after a track starts playing and enableRichPresence is false', () => {
            // Arrange
            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = false;
            ipcProxyMock.reset();

            playbackServicePlaybackStartedMock.next(
                new PlaybackStarted(new TrackModel(new Track('Path1'), dateTimeMock.object, translatorServiceMock.object, ''), false),
            );

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });

        it('should not set Discord presence to "Paused" after a track is paused and enableRichPresence is false', () => {
            // Arrange
            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = false;
            ipcProxyMock.reset();

            playbackServicePlaybackPausedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });

        it('should not set Discord presence to "Playing" after a track is resumed and enableRichPresence is false', () => {
            // Arrange
            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = false;
            ipcProxyMock.reset();

            playbackServicePlaybackResumedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });

        it('should not set Discord presence to "Playing" after a track is skipped and enableRichPresence is false and playbackService can pause', () => {
            // Arrange
            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = false;
            ipcProxyMock.reset();

            playbackServicePlaybackSkippedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });

        it('should not set Discord presence to "Playing" after a track is skipped and enableRichPresence is false and playbackService cannot pause', () => {
            // Arrange
            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = false;
            ipcProxyMock.reset();

            playbackServicePlaybackSkippedMock.next();

            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });

        it('should not clear Discord presence after a track is stopped and enableRichPresence is false', () => {
            // Arrange
            setUpPlaybackServiceMock(false, false);
            const service: DiscordService = createDiscordService();

            // Act
            service.enableDiscordRichPresence = false;
            ipcProxyMock.reset();

            playbackServicePlaybackStoppedMock.next();

            // Assert
            ipcProxyMock.verify((x) => x.sendToMainProcess('discord-api-command', It.isAny()), Times.never());
        });
    });

    describe('presence edge cases', () => {
        it('should cancel pending updatePresence timeout when playback stops within 1 second', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            setUpPlaybackServiceMock(true, true);
            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            // Act
            service.initialize();
            jest.advanceTimersByTime(500);
            playbackServicePlaybackStoppedMock.next();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.ClearPresence, undefined)),
                Times.once(),
            );
            ipcProxyMock.verify(
                (x) =>
                    x.sendToMainProcess(
                        'discord-api-command',
                        It.is((cmd: DiscordApiCommand) => cmd.commandType === DiscordApiCommandType.SetPresence),
                    ),
                Times.never(),
            );
        });

        it('should cancel pending updatePresence timeout when Rich Presence is disabled within 1 second', () => {
            // Arrange
            setUpPlaybackServiceMock(true, true);
            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            // Act
            service.enableDiscordRichPresence = true;
            jest.advanceTimersByTime(500);
            service.enableDiscordRichPresence = false;
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.ClearPresence, undefined)),
                Times.once(),
            );
            ipcProxyMock.verify(
                (x) =>
                    x.sendToMainProcess(
                        'discord-api-command',
                        It.is((cmd: DiscordApiCommand) => cmd.commandType === DiscordApiCommandType.SetPresence),
                    ),
                Times.never(),
            );
        });

        it('should not duplicate IPC sends on playback events when initialize is called twice while enabled', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            setUpPlaybackServiceMock(false, true);
            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            // Act
            service.initialize();
            service.initialize();
            jest.runAllTimers();
            ipcProxyMock.reset();

            playbackServicePlaybackStartedMock.next(new PlaybackStarted(trackModel, false));
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) =>
                    x.sendToMainProcess(
                        'discord-api-command',
                        It.is((cmd: DiscordApiCommand) => cmd.commandType === DiscordApiCommandType.SetPresence),
                    ),
                Times.once(),
            );
        });

        it('should calculate endTime using playbackSpeed when playing', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            dateProxyMock.reset();
            dateProxyMock.setup((x) => x.now()).returns(() => 20000);
            setUpPlaybackServiceMock(true, true, new PlaybackProgress(10, 100), 1.5);
            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 10000,
                endTime: 80000,
                type: 2,
                statusDisplayType: 2,
            };

            // Act
            service.initialize();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should fall back to playbackSpeed 1 when playbackSpeed is not positive', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            setUpPlaybackServiceMock(true, true, new PlaybackProgress(2, 120), 0);
            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            // Act
            service.initialize();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set endTime to 0 when playing and totalSeconds is 0', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            setUpPlaybackServiceMock(true, true, new PlaybackProgress(0, 0), 1);
            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 5000,
                endTime: 0,
                type: 2,
                statusDisplayType: 2,
            };

            // Act
            service.initialize();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set endTime to 0 when paused', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            setUpPlaybackServiceMock(false, false, new PlaybackProgress(10, 100), 1.5);
            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'pause',
                smallImageText: 'Paused',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: false,
                startTime: 0,
                endTime: 0,
                type: 2,
                statusDisplayType: 2,
            };

            // Act
            service.initialize();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should set largeImageText to rawAlbumTitle when present', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            track.albumTitle = 'My Album';
            setUpPlaybackServiceMock(true, true);
            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'My Album',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            // Act
            service.initialize();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });

        it('should fall back largeImageText to playing-with-dopamine when rawAlbumTitle is empty', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            track.albumTitle = '   ';
            setUpPlaybackServiceMock(true, true);
            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            const args: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'Playing with Dopamine',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            // Act
            service.initialize();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, args)),
                Times.once(),
            );
        });
    });

    describe('album artwork resolution', () => {
        async function flushMicrotasksAsync(): Promise<void> {
            await Promise.resolve();
            await Promise.resolve();
        }

        it('should immediately send cached artwork URL without calling resolveArtworkUrlAsync', () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            settingsMock.downloadMissingAlbumCovers = true;
            track.albumTitle = 'My Album';
            setUpPlaybackServiceMock(true, true);

            const cachedUrl: string = 'https://lastfm.freetls.fastly.net/i/u/300x300/cached.png';
            discordArtworkResolverMock.reset();
            discordArtworkResolverMock.setup((x) => x.lookupCache(trackModel)).returns(() => ({ hit: true, url: cachedUrl }));

            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            const expectedArgs: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: cachedUrl,
                largeImageText: 'My Album',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            // Act
            service.initialize();
            jest.runAllTimers();

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, expectedArgs)),
                Times.once(),
            );
            discordArtworkResolverMock.verify((x) => x.resolveArtworkUrlAsync(It.isAny()), Times.never());
        });

        it('should immediately send icon then upgrade presence when artwork resolves asynchronously', async () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            settingsMock.downloadMissingAlbumCovers = true;
            track.albumTitle = 'My Album';
            setUpPlaybackServiceMock(true, true);

            const resolvedUrl: string = 'https://lastfm.freetls.fastly.net/i/u/300x300/upgraded.png';
            let nowCalls: number = 0;
            dateProxyMock.reset();
            dateProxyMock.setup((x) => x.now()).returns(() => (++nowCalls === 1 ? 5000 : 6500));

            let resolveArtwork!: (url: string | undefined) => void;
            discordArtworkResolverMock.reset();
            discordArtworkResolverMock.setup((x) => x.lookupCache(trackModel)).returns(() => ({ hit: false, url: undefined }));
            discordArtworkResolverMock
                .setup((x) => x.resolveArtworkUrlAsync(trackModel))
                .returns(
                    () =>
                        new Promise<string | undefined>((resolve) => {
                            resolveArtwork = resolve;
                        }),
                );

            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            // Act
            service.initialize();
            jest.runAllTimers();

            const initialArgs: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: 'icon',
                largeImageText: 'My Album',
                shouldSendTimestamps: true,
                startTime: 3000,
                endTime: 123000,
                type: 2,
                statusDisplayType: 2,
            };

            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, initialArgs)),
                Times.once(),
            );

            resolveArtwork(resolvedUrl);
            await flushMicrotasksAsync();

            const upgradedArgs: PresenceArgs = {
                title: 'title',
                artists: 'artist1, artist2',
                smallImageKey: 'play',
                smallImageText: 'Playing',
                largeImageKey: resolvedUrl,
                largeImageText: 'My Album',
                shouldSendTimestamps: true,
                startTime: 4500,
                endTime: 124500,
                type: 2,
                statusDisplayType: 2,
            };

            // Assert
            ipcProxyMock.verify(
                (x) => x.sendToMainProcess('discord-api-command', new DiscordApiCommand(DiscordApiCommandType.SetPresence, upgradedArgs)),
                Times.once(),
            );
        });

        it('should keep icon without re-fetching on negative cache hit and not send duplicate presence on miss', async () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            settingsMock.downloadMissingAlbumCovers = true;
            track.albumTitle = 'My Album';
            setUpPlaybackServiceMock(true, true);

            // Case 1: negative cache hit
            discordArtworkResolverMock.reset();
            discordArtworkResolverMock.setup((x) => x.lookupCache(trackModel)).returns(() => ({ hit: true, url: undefined }));

            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            service.initialize();
            jest.runAllTimers();

            discordArtworkResolverMock.verify((x) => x.resolveArtworkUrlAsync(It.isAny()), Times.never());
            ipcProxyMock.verify(
                (x) =>
                    x.sendToMainProcess(
                        'discord-api-command',
                        It.is((cmd: DiscordApiCommand) => cmd.commandType === DiscordApiCommandType.SetPresence),
                    ),
                Times.once(),
            );

            // Case 2: cache miss resolving to undefined
            ipcProxyMock.reset();
            discordArtworkResolverMock.reset();
            discordArtworkResolverMock.setup((x) => x.lookupCache(trackModel)).returns(() => ({ hit: false, url: undefined }));
            discordArtworkResolverMock.setup((x) => x.resolveArtworkUrlAsync(trackModel)).returns(() => Promise.resolve(undefined));

            playbackServicePlaybackStartedMock.next(new PlaybackStarted(trackModel, false));
            jest.runAllTimers();
            await flushMicrotasksAsync();

            ipcProxyMock.verify(
                (x) =>
                    x.sendToMainProcess(
                        'discord-api-command',
                        It.is((cmd: DiscordApiCommand) => cmd.commandType === DiscordApiCommandType.SetPresence),
                    ),
                Times.once(),
            );
        });

        it('should ignore stale async artwork resolution after rapid track skip', async () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            settingsMock.downloadMissingAlbumCovers = true;
            track.albumTitle = 'Album 1';

            const track2: Track = new Track('path-2');
            track2.trackTitle = 'title 2';
            track2.artists = 'artist 2';
            track2.albumTitle = 'Album 2';
            const trackModel2: TrackModel = new TrackModel(track2, dateTimeMock.object, translatorServiceMock.object, '');

            let currentTrack: TrackModel = trackModel;
            setUpPlaybackServiceMock(true, true, new PlaybackProgress(2, 120), 1, () => currentTrack);

            let resolveTrack1Artwork!: (url: string | undefined) => void;
            discordArtworkResolverMock.reset();
            discordArtworkResolverMock.setup((x) => x.lookupCache(It.isAny())).returns(() => ({ hit: false, url: undefined }));
            discordArtworkResolverMock
                .setup((x) => x.resolveArtworkUrlAsync(trackModel))
                .returns(
                    () =>
                        new Promise<string | undefined>((resolve) => {
                            resolveTrack1Artwork = resolve;
                        }),
                );
            discordArtworkResolverMock
                .setup((x) => x.resolveArtworkUrlAsync(trackModel2))
                .returns(() => Promise.resolve(undefined));

            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            // Act: start track 1 and allow debounce to fire
            service.initialize();
            jest.runAllTimers();
            ipcProxyMock.reset();

            // Rapid skip to track 2 before track 1 artwork finishes resolving
            currentTrack = trackModel2;
            playbackServicePlaybackStartedMock.next(new PlaybackStarted(trackModel2, false));

            // Track 1 artwork finishes while track 2 is still in debounce window
            resolveTrack1Artwork('https://lastfm.freetls.fastly.net/i/u/300x300/stale.png');
            await flushMicrotasksAsync();

            // Assert: stale artwork for track 1 is never sent
            ipcProxyMock.verify(
                (x) =>
                    x.sendToMainProcess(
                        'discord-api-command',
                        It.is(
                            (cmd: DiscordApiCommand) =>
                                cmd.commandType === DiscordApiCommandType.SetPresence &&
                                (cmd.args as PresenceArgs).largeImageKey === 'https://lastfm.freetls.fastly.net/i/u/300x300/stale.png',
                        ),
                    ),
                Times.never(),
            );

            // Track 2 debounce fires with icon
            jest.runAllTimers();
            await flushMicrotasksAsync();

            ipcProxyMock.verify(
                (x) =>
                    x.sendToMainProcess(
                        'discord-api-command',
                        It.is(
                            (cmd: DiscordApiCommand) =>
                                cmd.commandType === DiscordApiCommandType.SetPresence &&
                                (cmd.args as PresenceArgs).title === 'title 2' &&
                                (cmd.args as PresenceArgs).largeImageKey === 'icon',
                        ),
                    ),
                Times.once(),
            );
        });

        it('should still resolve artwork when downloadMissingAlbumCovers is false as long as Discord Rich Presence is enabled', async () => {
            // Arrange
            settingsMock.enableDiscordRichPresence = true;
            settingsMock.downloadMissingAlbumCovers = false;
            track.albumTitle = 'My Album';
            setUpPlaybackServiceMock(true, true);

            const resolvedUrl: string = 'https://cdn-images.dzcdn.net/images/cover/abc/500x500-000000-80-0-0.jpg';
            discordArtworkResolverMock.reset();
            discordArtworkResolverMock.setup((x) => x.lookupCache(trackModel)).returns(() => ({ hit: false, url: undefined }));
            discordArtworkResolverMock.setup((x) => x.resolveArtworkUrlAsync(trackModel)).returns(() => Promise.resolve(resolvedUrl));

            const service: DiscordService = createDiscordService();
            jest.useFakeTimers();

            // Act
            service.initialize();
            jest.runAllTimers();
            await flushMicrotasksAsync();

            // Assert
            discordArtworkResolverMock.verify((x) => x.lookupCache(trackModel), Times.once());
            discordArtworkResolverMock.verify((x) => x.resolveArtworkUrlAsync(trackModel), Times.once());
            ipcProxyMock.verify(
                (x) =>
                    x.sendToMainProcess(
                        'discord-api-command',
                        It.is(
                            (cmd: DiscordApiCommand) =>
                                cmd.commandType === DiscordApiCommandType.SetPresence &&
                                (cmd.args as PresenceArgs).largeImageKey === resolvedUrl,
                        ),
                    ),
                Times.once(),
            );
        });
    });
});
