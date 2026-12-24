### language: fr

### namespace: io
## Files and formats (crates/sue-io), as Settings and the tools show them.
## The texts stay English in the code; they are read here through
## sue_lang::translate("io", ...).

## Built-in codecs

codec-decode-jpeg-reconstruction = décodage, reconstruction JPEG
codec-lossless-encode = encodage sans perte
codec-decode-encode = décoder, encoder
codec-decode = décoder
codec-16-bit-pcm-encode = encodage PCM 16 bits
codec-hex-and-byte-map = carte hexadécimale et des octets
codec-anything-else = Autre
codec-built-in = intégré

## Export operations (picture_ops.rs, audio.rs)

filter-lanczos = Lanczos (le plus net)
filter-bicubic = Bicubique
filter-bilinear = Bilinéaire (doux)
filter-nearest = Au plus proche (pixel art)
the-picture-has-no-pixels = l’image ne contient aucun pixel
float-pictures-are-not-converted-yet = les images à virgule flottante ne sont pas encore converties
jpeg-xl-writing-not-build = l’export JPEG XL n’est pas disponible dans cette version

## Brush files and the brush library (brushes/sut.rs, brushes/library.rs)

not-a-clip-studio-paint-sub-tool = ce n’est pas un sous-outil Clip Studio Paint
the-file-holds-no-sub-tool = le fichier ne contient aucun sous-outil
a-picture-the-brush-uses-is-missing = une image utilisée par le pinceau est introuvable
the-file-holds-no-brushes = le fichier ne contient aucun pinceau
edit-brushes = Modifier les pinceaux
brushes-library = Pinceaux
custom-brushes = Personnalisés

## The groups Sue's built-in brushes are listed under (sue_brush::presets)

brush-group-pen = Plume
brush-group-marker = Marqueur
brush-group-pencil = Crayon
brush-group-pastel = Pastel
brush-group-watercolor = Aquarelle
brush-group-thick-paint = Peinture épaisse
brush-group-ink = Encre
brush-group-airbrush = Aérographe
brush-group-effect = Effet
brush-group-flower = Fleurs
brush-group-clothing = Vêtements
brush-group-lines = Lignes
brush-group-eraser = Gomme
trimming-left-no-sound = le découpage a supprimé tout le son

## Names of the formats exports write (sue_io::PICTURE_SAVE_TYPES and
## the sound page)

png-picture = Image PNG
jpeg-xl-picture = Image JPEG XL
jpeg-picture = Image JPEG
webp-picture = Image WebP
tiff-picture = Image TIFF
bmp-picture = Image BMP
tga-picture = Image TGA
gif-picture = Image GIF
qoi-picture = Image QOI
ico-picture = Image ICO
ppm-picture = Image PPM
wav-sound = Audio WAV
flac-sound = Audio FLAC
aiff-sound = Audio AIFF
## Movie export (video.rs, and sue_platform::movie)

movie-format-mp4-h264 = MP4 (H.264)
movie-format-avi-mjpeg = AVI (Motion JPEG)
movie-quality-small = Fichier compact
movie-quality-normal = Normal
movie-quality-high = Haute qualité
movie-padded-note = Le MP4 exige une largeur et une hauteur paires : un pixel sera ajouté
movie-no-encoder = aucun encodeur MP4 (H.264) n’est disponible sur ce système
movie-no-sound-track = ce format vidéo ne prend pas en charge le son
movie-wrong-size = chaque image doit avoir les mêmes dimensions que la vidéo
movie-bad-size = les dimensions de la vidéo ne sont pas prises en charge par ce format
movie-bad-rate = la fréquence d’images n’est pas valide
movie-bad-sound = la fréquence ou le nombre de canaux audio n’est pas compatible avec ce format
movie-no-pixels = l’image ne contient aucun pixel RGBA 8 bits
movie-no-frames = la vidéo ne contient aucune image
movie-encoder-failed = l’encodeur du système a échoué
brush-group-blend = Mélange

### namespace: language
## How English describes itself. Every language has this file: its name
## in its own script, whether it waits for a native speaker's review, and
## how it writes numbers.

language-name = Français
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
blend-darken = Assombrir
blend-multiply = Produit
blend-color-burn = Densité couleur +
blend-linear-burn = Densité linéaire +
blend-subtract = Soustraction
blend-darker-color = Couleur plus foncée
blend-lighten = Éclaircir
blend-screen = Écran
blend-color-dodge = Densité couleur -
blend-add = Addition
blend-lighter-color = Couleur plus claire
blend-overlay = Incrustation
blend-soft-light = Lumière tamisée
blend-hard-light = Lumière crue
blend-vivid-light = Lumière vive
blend-linear-light = Lumière linéaire
blend-pin-light = Lumière ponctuelle
blend-hard-mix = Mélange maximal
blend-difference = Différence
blend-exclusion = Exclusion
blend-divide = Division
blend-hue = Teinte
blend-saturation = Saturation
blend-color = Couleur
blend-luminosity = Luminosité
blend-glow-dodge = Densité éclat
blend-add-glow = Addition (éclat)
blend-brightness = Luminosité
blend-through = À travers

