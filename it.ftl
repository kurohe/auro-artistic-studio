### language: it

### namespace: io
## Files and formats (crates/sue-io), as Settings and the tools show them.
## The texts stay English in the code; they are read here through
## sue_lang::translate("io", ...).

## Built-in codecs

codec-decode-jpeg-reconstruction = decodifica, ricostruzione JPEG
codec-lossless-encode = codifica senza perdita
codec-decode-encode = decodifica, codifica
codec-decode = Decodifica
codec-16-bit-pcm-encode = codifica PCM a 16 bit
codec-hex-and-byte-map = mappa esadecimale e dei byte
codec-anything-else = Altro
codec-built-in = integrato

## Export operations (picture_ops.rs, audio.rs)

filter-lanczos = Lanczos (massima nitidezza)
filter-bicubic = Bicubico
filter-bilinear = Bilineare (morbido)
filter-nearest = Vicino più prossimo (pixel art)
the-picture-has-no-pixels = l'immagine non contiene pixel
float-pictures-are-not-converted-yet = le immagini in virgola mobile non sono ancora convertite
jpeg-xl-writing-not-build = l'esportazione JPEG XL non è disponibile in questa build

## Brush files and the brush library (brushes/sut.rs, brushes/library.rs)

not-a-clip-studio-paint-sub-tool = non è un sottostrumento di Clip Studio Paint
the-file-holds-no-sub-tool = il file non contiene sottostrumenti
a-picture-the-brush-uses-is-missing = manca un'immagine utilizzata dal pennello
the-file-holds-no-brushes = il file non contiene pennelli
edit-brushes = Modifica pennelli
brushes-library = Pennelli
custom-brushes = Personalizzati

## The groups Sue's built-in brushes are listed under (sue_brush::presets)

brush-group-pen = Penna
brush-group-marker = Pennarello
brush-group-pencil = Matita
brush-group-pastel = Pastello
brush-group-watercolor = Acquerello
brush-group-thick-paint = Pittura densa
brush-group-ink = Inchiostro
brush-group-airbrush = Aerografo
brush-group-effect = Effetto
brush-group-flower = Fiori
brush-group-clothing = Abbigliamento
brush-group-lines = Linee
brush-group-eraser = Gomma
trimming-left-no-sound = il taglio ha eliminato tutto l'audio

## Names of the formats exports write (sue_io::PICTURE_SAVE_TYPES and
## the sound page)

png-picture = Immagine PNG
jpeg-xl-picture = Immagine JPEG XL
jpeg-picture = Immagine JPEG
webp-picture = Immagine WebP
tiff-picture = Immagine TIFF
bmp-picture = Immagine BMP
tga-picture = Immagine TGA
gif-picture = Immagine GIF
qoi-picture = Immagine QOI
ico-picture = Immagine ICO
ppm-picture = Immagine PPM
wav-sound = Audio WAV
flac-sound = Audio FLAC
aiff-sound = Audio AIFF
## Movie export (video.rs, and sue_platform::movie)

movie-format-mp4-h264 = MP4 (H.264)
movie-format-avi-mjpeg = AVI (Motion JPEG)
movie-quality-small = File piccolo
movie-quality-normal = Normale
movie-quality-high = Alta qualità
movie-padded-note = MP4 richiede larghezza e altezza pari: verrà aggiunto un pixel
movie-no-encoder = su questo sistema non è disponibile un codificatore MP4 (H.264)
movie-no-sound-track = questo formato video non supporta l'audio
movie-wrong-size = ogni fotogramma deve avere le stesse dimensioni del video
movie-bad-size = le dimensioni del video non sono supportate dal formato
movie-bad-rate = la frequenza dei fotogrammi non è valida
movie-bad-sound = la frequenza o il numero di canali audio non è compatibile con il formato
movie-no-pixels = il fotogramma non contiene pixel RGBA a 8 bit
movie-no-frames = il video non contiene fotogrammi
movie-encoder-failed = il codificatore di sistema non è riuscito
brush-group-blend = Fusione

### namespace: language
## How English describes itself. Every language has this file: its name
## in its own script, whether it waits for a native speaker's review, and
## how it writes numbers.

language-name = Italiano
# "draft" until a native speaker has reviewed it; English is the source.
language-status = draft
number-decimal = .
number-group = ,

### namespace: model
## The shared data models (crates/sue-model), as studios show them.
## Their names stay English in the code and in files; studios read them
## here through sue_lang::translate("model", ...).

## Blend modes

blend-normal = Normale
blend-darken = Scurisci
blend-multiply = Moltiplica
blend-color-burn = Brucia colore
blend-linear-burn = Brucia lineare
blend-subtract = Sottrai
blend-darker-color = Colore più scuro
blend-lighten = Schiarisci
blend-screen = Scolora
blend-color-dodge = Scherma colore
blend-add = Aggiungi
blend-lighter-color = Colore più chiaro
blend-overlay = Sovrapponi
blend-soft-light = Luce soffusa
blend-hard-light = Luce intensa
blend-vivid-light = Luce vivida
blend-linear-light = Luce lineare
blend-pin-light = Luce puntiforme
blend-hard-mix = Miscela dura
blend-difference = Differenza
blend-exclusion = Esclusione
blend-divide = Dividi
blend-hue = Tonalità
blend-saturation = Saturazione
blend-color = Colore
blend-luminosity = Luminosità
blend-glow-dodge = Schermatura bagliore
blend-add-glow = Aggiungi (bagliore)
blend-brightness = Luminosità
blend-through = Attraverso

