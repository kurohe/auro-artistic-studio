### language: de

### namespace: io
## Files and formats (crates/sue-io), as Settings and the tools show them.
## The texts stay English in the code; they are read here through
## sue_lang::translate("io", ...).

## Built-in codecs

codec-decode-jpeg-reconstruction = Dekodierung, JPEG-Rekonstruktion
codec-lossless-encode = verlustfreie Kodierung
codec-decode-encode = Dekodieren, kodieren
codec-decode = Dekodieren
codec-16-bit-pcm-encode = 16-Bit-PCM-Kodierung
codec-hex-and-byte-map = Hexadezimal- und Byte-Zuordnung
codec-anything-else = Sonstiges
codec-built-in = integriert

## Export operations (picture_ops.rs, audio.rs)

filter-lanczos = Lanczos (höchste Schärfe)
filter-bicubic = Bikubisch
filter-bilinear = Bilinear (weich)
filter-nearest = Nächster Nachbar (Pixel-Art)
the-picture-has-no-pixels = das Bild enthält keine Pixel
float-pictures-are-not-converted-yet = Bilder mit Gleitkommawerten werden noch nicht konvertiert
jpeg-xl-writing-not-build = der JPEG-XL-Export ist in diesem Build nicht verfügbar

## Brush files and the brush library (brushes/sut.rs, brushes/library.rs)

not-a-clip-studio-paint-sub-tool = kein Clip-Studio-Paint-Unterwerkzeug
the-file-holds-no-sub-tool = die Datei enthält kein Unterwerkzeug
a-picture-the-brush-uses-is-missing = ein vom Pinsel verwendetes Bild fehlt
the-file-holds-no-brushes = die Datei enthält keine Pinsel
edit-brushes = Pinsel bearbeiten
brushes-library = Pinsel
custom-brushes = Benutzerdefiniert

## The groups Sue's built-in brushes are listed under (sue_brush::presets)

brush-group-pen = Stift
brush-group-marker = Marker
brush-group-pencil = Bleistift
brush-group-pastel = Pastell
brush-group-watercolor = Aquarell
brush-group-thick-paint = Dick auftragende Farbe
brush-group-ink = Tusche
brush-group-airbrush = Airbrush
brush-group-effect = Effekt
brush-group-flower = Blumen
brush-group-clothing = Kleidung
brush-group-lines = Linien
brush-group-eraser = Radierer
trimming-left-no-sound = durch das Kürzen ist kein Ton übrig geblieben

## Names of the formats exports write (sue_io::PICTURE_SAVE_TYPES and
## the sound page)

png-picture = PNG-Bild
jpeg-xl-picture = JPEG-XL-Bild
jpeg-picture = JPEG-Bild
webp-picture = WebP-Bild
tiff-picture = TIFF-Bild
bmp-picture = BMP-Bild
tga-picture = TGA-Bild
gif-picture = GIF-Bild
qoi-picture = QOI-Bild
ico-picture = ICO-Bild
ppm-picture = PPM-Bild
wav-sound = WAV-Audio
flac-sound = FLAC-Audio
aiff-sound = AIFF-Audio
## Movie export (video.rs, and sue_platform::movie)

movie-format-mp4-h264 = MP4 (H.264)
movie-format-avi-mjpeg = AVI (Motion JPEG)
movie-quality-small = Kleine Datei
movie-quality-normal = Normal
movie-quality-high = Hohe Qualität
movie-padded-note = MP4 benötigt gerade Breiten- und Höhenmaße: Ein Pixel wird hinzugefügt
movie-no-encoder = auf diesem System ist kein MP4-(H.264)-Encoder verfügbar
movie-no-sound-track = dieses Videoformat unterstützt keinen Ton
movie-wrong-size = jedes Einzelbild muss dieselben Abmessungen wie das Video haben
movie-bad-size = die Videogröße liegt außerhalb des vom Format unterstützten Bereichs
movie-bad-rate = die Bildrate ist ungültig
movie-bad-sound = die Audio-Abtastrate oder Kanalanzahl ist mit diesem Format nicht kompatibel
movie-no-pixels = das Einzelbild enthält keine 8-Bit-RGBA-Pixel
movie-no-frames = das Video enthält keine Einzelbilder
movie-encoder-failed = der Systemencoder ist fehlgeschlagen
brush-group-blend = Mischen

### namespace: language
## How English describes itself. Every language has this file: its name
## in its own script, whether it waits for a native speaker's review, and
## how it writes numbers.

language-name = Deutsch
# "draft" until a native speaker has reviewed it; English is the source.
language-status = draft
number-decimal = .
number-group = ,

### namespace: model
## The shared data models (crates/sue-model), as studios show them.
## Their names stay English in the code and in files; studios read them
## here through sue_lang::translate("model", ...).

## Blend modes

blend-normal = Normal
blend-darken = Abdunkeln
blend-multiply = Multiplizieren
blend-color-burn = Farbig nachbelichten
blend-linear-burn = Linear nachbelichten
blend-subtract = Subtrahieren
blend-darker-color = Dunklere Farbe
blend-lighten = Aufhellen
blend-screen = Negativ multiplizieren
blend-color-dodge = Farbig abwedeln
blend-add = Addieren
blend-lighter-color = Hellere Farbe
blend-overlay = Ineinanderkopieren
blend-soft-light = Weiches Licht
blend-hard-light = Hartes Licht
blend-vivid-light = Strahlendes Licht
blend-linear-light = Lineares Licht
blend-pin-light = Lichtpunkt
blend-hard-mix = Hart mischen
blend-difference = Differenz
blend-exclusion = Ausschluss
blend-divide = Dividieren
blend-hue = Farbton
blend-saturation = Sättigung
blend-color = Farbe
blend-luminosity = Luminanz
blend-glow-dodge = Glanz abwedeln
blend-add-glow = Addieren (Glanz)
blend-brightness = Helligkeit
blend-through = Durchreichen

