`tone-opus.ogg` is one second of synthetic 440 Hz mono audio at 48 kHz.
It was generated locally with `ffmpeg -f lavfi -i sine=frequency=440:sample_rate=48000 -t 1 -map_metadata -1 -c:a libopus -b:a 24k tone-opus.ogg`.
Tests decode the checked-in bytes with the bundled codec; no FFmpeg or online media is needed to run them.

`tone-fragmented.m4a` is twelve seconds of synthetic 440 Hz AAC audio in a fragmented MP4 container with a `sidx` atom.
It was generated locally with `ffmpeg -f lavfi -i sine=frequency=440:duration=12 -c:a aac -b:a 64k -movflags frag_keyframe+empty_moov+default_base_moof+global_sidx -frag_duration 500000 tone-fragmented.m4a`.
It reproduces the streaming layout used by remote sources; tests serve it over a local Range server without external media.
