import assert from 'node:assert/strict';
import { test } from 'node:test';
import { pathKey, playlistTracks } from './playlist-match.ts';

const tracks = [
    { id: 1, path: 'C:\\Music\\A\\one.flac' },
    { id: 2, path: 'C:/Music/B/two.mp3' },
];

test('pathKey normalizes separators, case and dot segments', () => {
    assert.equal(pathKey('C:\\Music\\A\\one.flac'), 'c:/music/a/one.flac');
    assert.equal(pathKey('c:/Music/./B/../A/one.flac'), 'c:/music/a/one.flac');
});

test('playlistTracks keeps playlist order and duplicates, drops missing tracks', () => {
    const found = playlistTracks(
        [
            'c:/music/b/two.mp3',
            'C:\\Music\\A\\one.flac',
            'C:\\Music\\missing.mp3',
            'c:/music/b/two.mp3',
        ],
        tracks,
    );
    assert.deepEqual(
        found.map((t) => t.id),
        [2, 1, 2],
    );
});

test('playlistTracks returns empty for empty entries', () => {
    assert.deepEqual(playlistTracks([], tracks), []);
});
