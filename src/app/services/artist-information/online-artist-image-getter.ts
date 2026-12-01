import { Injectable } from '@angular/core';
import { searchDeezerArtistImageUrlsAsync } from '../../common/api/deezer/deezer-image-search';
import { FanartApi } from '../../common/api/fanart/fanart.api';
import { ImageProcessor } from '../../common/image-processor';
import { Constants } from '../../common/application/constants';
import { StringUtils } from '../../common/utils/string-utils';

@Injectable()
export class OnlineArtistImageGetter {
    public constructor(
        private imageProcessor: ImageProcessor,
        private fanartApi: FanartApi,
    ) {}

    public async getArtistImageAsync(musicBrainzId: string): Promise<string> {
        if (StringUtils.isNullOrWhiteSpace(musicBrainzId)) {
            return '';
        }

        // Last.fm was so nice to break their artist image API. So we need to get images from elsewhere.
        return (await this.fanartApi.getArtistThumbnailAsync(musicBrainzId)) ?? '';
    }

    public async getResizedArtistImageAsync(musicBrainzId: string, maximumSize: number): Promise<string> {
        const artistImageUrl: string = await this.getArtistImageAsync(musicBrainzId);

        if (StringUtils.isNullOrWhiteSpace(artistImageUrl)) {
            return '';
        }

        return await this.resizeArtistImageAsync(artistImageUrl, maximumSize);
    }

    public async getArtistImageByNameAsync(artistName: string): Promise<string> {
        if (StringUtils.isNullOrWhiteSpace(artistName)) {
            return '';
        }

        const urls: string[] = await searchDeezerArtistImageUrlsAsync(artistName);
        return urls[0] ?? '';
    }

    public async getResizedArtistImageByNameAsync(artistName: string, maximumSize: number): Promise<string> {
        const artistImageUrl: string = await this.getArtistImageByNameAsync(artistName);

        if (StringUtils.isNullOrWhiteSpace(artistImageUrl)) {
            return '';
        }

        return await this.resizeArtistImageAsync(artistImageUrl, maximumSize);
    }

    private async resizeArtistImageAsync(artistImageUrl: string, maximumSize: number): Promise<string> {
        const artistImageAsBuffer: Buffer = await this.imageProcessor.convertOnlineImageToBufferAsync(artistImageUrl);
        const resizedArtistImageAsBuffer: Buffer = await this.imageProcessor.toResizedJpegBufferAsync(
            artistImageAsBuffer,
            maximumSize,
            maximumSize,
            Constants.cachedArtworkJpegQuality,
        );

        return this.imageProcessor.convertBufferToImageUrl(resizedArtistImageAsBuffer);
    }
}
