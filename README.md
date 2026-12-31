# Absolute Flow

Talk instead of type. Hold a key, speak, and your words appear where your cursor is. It works offline, in English.

## Download

[Get the latest version](https://github.com/madebykushagra/absolute-flow/releases/latest) (v0.2.0 ZIP: about 38.3 MB). Windows may warn that the app is unrecognised because it isn't code-signed: choose **More info**, then **Run anyway**.

## Using it

1. Unzip the download into a folder you own, such as Documents (not Program Files).
2. Run `Absolute Flow.exe`. Settings open the first time, and the app then lives in the tray.
3. Click into any app, hold **Right Ctrl**, speak, and let go. (Settings also offers press to start and press to stop, or **Hold or double-tap**: hold to talk, or tap twice to record hands-free and tap once to stop.)

## If something's off

- **"Windows protected your PC":** the app isn't code-signed. Choose More info, then Run anyway.
- **No text appears:** allow microphone access for desktop apps in Windows privacy settings.
- **First word missing:** turn on Settings > Audio > Keep the mic open.
- **Administrator windows:** a normal app can't type into them.

## Speech recognition and punctuation

The bundled speech-recognition engine is [tinyasr](https://github.com/dkaraush/tinyasr) by dkaraush. It runs offline, and Absolute Flow uses it for English.

Automatic punctuation is on by default. You can turn it off in Settings > Text > Punctuation.

## Privacy

Your speech is recognised on your PC. Absolute Flow's code has no networking: it doesn't send your audio or text anywhere, and it doesn't save your recordings.

The text then goes into the app you're typing in, which handles it from there. By default, text over 200 characters is pasted using the clipboard, so Windows clipboard history or sync, or a clipboard manager, may pick it up. Keeping a transcript history in `history.txt` is off by default.

## For developers

`cargo build --release` (not tested with MSVC). Put the `models` folder next to the built app.

## Credit and licence

GPL-3.0-or-later, see `LICENSE.txt`. The speech engine and models are [tinyasr](https://github.com/dkaraush/tinyasr) by dkaraush.

---

*Made by Kushagra*
