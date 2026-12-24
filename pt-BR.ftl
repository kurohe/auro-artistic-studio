### language: pt-BR

### namespace: io
## Files and formats (crates/sue-io), as Settings and the tools show them.
## The texts stay English in the code; they are read here through
## sue_lang::translate("io", ...).

## Built-in codecs

codec-decode-jpeg-reconstruction = decodificação, reconstrução JPEG
codec-lossless-encode = codificação sem perdas
codec-decode-encode = decodificar, codificar
codec-decode = decodificar
codec-16-bit-pcm-encode = codificação PCM de 16 bits
codec-hex-and-byte-map = mapa hexadecimal e de bytes
codec-anything-else = Qualquer outra coisa
codec-built-in = integrado

## Export operations (picture_ops.rs, audio.rs)

filter-lanczos = Lanczos (mais nítido)
filter-bicubic = Bicúbico
filter-bilinear = Bilinear (suave)
filter-nearest = Vizinho mais próximo (pixel art)
the-picture-has-no-pixels = a imagem não tem pixels
float-pictures-are-not-converted-yet = imagens de ponto flutuante ainda não são convertidas
jpeg-xl-writing-not-build = a gravação de JPEG XL não está disponível nesta compilação

## Brush files and the brush library (brushes/sut.rs, brushes/library.rs)

not-a-clip-studio-paint-sub-tool = não é uma subferramenta do Clip Studio Paint
the-file-holds-no-sub-tool = o arquivo não contém nenhuma subferramenta
a-picture-the-brush-uses-is-missing = está faltando uma imagem usada pelo pincel
the-file-holds-no-brushes = o arquivo não contém pincéis
edit-brushes = Editar pincéis
brushes-library = Pincéis
custom-brushes = Personalizados

## The groups Sue's built-in brushes are listed under (sue_brush::presets)

brush-group-pen = Caneta
brush-group-marker = Marcador
brush-group-pencil = Lápis
brush-group-pastel = Pastel
brush-group-watercolor = Aquarela
brush-group-thick-paint = Pintura espessa
brush-group-ink = Tinta
brush-group-airbrush = Aerógrafo
brush-group-effect = Efeito
brush-group-flower = Flor
brush-group-clothing = Roupa
brush-group-lines = Linhas
brush-group-eraser = Borracha
trimming-left-no-sound = o corte não deixou nenhum som

## Names of the formats exports write (sue_io::PICTURE_SAVE_TYPES and
## the sound page)

png-picture = imagem PNG
jpeg-xl-picture = imagem JPEG XL
jpeg-picture = imagem JPEG
webp-picture = imagem WebP
tiff-picture = imagem TIFF
bmp-picture = imagem BMP
tga-picture = imagem TGA
gif-picture = imagem GIF
qoi-picture = imagem QOI
ico-picture = imagem ICO
ppm-picture = imagem PPM
wav-sound = áudio WAV
flac-sound = áudio FLAC
aiff-sound = áudio AIFF
## Movie export (video.rs, and sue_platform::movie)

movie-format-mp4-h264 = MP4 (H.264)
movie-format-avi-mjpeg = AVI (Motion JPEG)
movie-quality-small = Arquivo pequeno
movie-quality-normal = Normal
movie-quality-high = Alta qualidade
movie-padded-note = O MP4 exige largura e altura pares: um pixel será adicionado
movie-no-encoder = este sistema não tem um codificador MP4 (H.264)
movie-no-sound-track = este formato de vídeo não inclui áudio
movie-wrong-size = todos os quadros devem ter o mesmo tamanho do vídeo
movie-bad-size = o tamanho do vídeo está fora dos limites permitidos pelo formato
movie-bad-rate = a taxa de quadros não é válida
movie-bad-sound = a taxa ou o número de canais do áudio não é compatível com o formato
movie-no-pixels = o quadro não tem pixels RGBA de 8 bits
movie-no-frames = o vídeo não tem quadros
movie-encoder-failed = o codificador do sistema falhou
brush-group-blend = Mesclagem

### namespace: language
## How English describes itself. Every language has this file: its name
## in its own script, whether it waits for a native speaker's review, and
## how it writes numbers.

language-name = Português (Brasil)
# "draft" until a native speaker has reviewed it; English is the source.
language-status = draft
number-decimal = ,
number-group = .

### namespace: model
## The shared data models (crates/sue-model), as studios show them.
## Their names stay English in the code and in files; studios read them
## here through sue_lang::translate("model", ...).

## Blend modes

blend-normal = Normal
blend-darken = Escurecer
blend-multiply = Multiplicação
blend-color-burn = Superexposição de cor
blend-linear-burn = Superexposição linear
blend-subtract = Subtrair
blend-darker-color = Cor mais escura
blend-lighten = Clarear
blend-screen = Divisão
blend-color-dodge = Subexposição de cor
blend-add = Adicionar
blend-lighter-color = Cor mais clara
blend-overlay = Sobrepor
blend-soft-light = Luz suave
blend-hard-light = Luz intensa
blend-vivid-light = Luz vívida
blend-linear-light = Luz linear
blend-pin-light = Luz pontual
blend-hard-mix = Mistura sólida
blend-difference = Diferença
blend-exclusion = Exclusão
blend-divide = Dividir
blend-hue = Matiz
blend-saturation = Saturação
blend-color = Cor
blend-luminosity = Luminosidade
blend-glow-dodge = Subexposição brilhante
blend-add-glow = Adicionar (brilho)
blend-brightness = Brilho
blend-through = Atravessar

### namespace: paint
## Sue Paint (crates/sue-paint).

applet-name = Auro Artistic Studio Paint
applet-summary = Pinte e desenhe ilustrações em camadas com canetas, pincéis, preenchimentos, seleções e filtros.

## anim.rs

register-to-light-table = Adicionar à mesa de luz
deregister-from-light-table = Remover da mesa de luz
edit-timeline = Editar linha do tempo
import-audio = Importar áudio { $name }
animation-folder-1 = Pasta de animação 1
new-timeline = Nova linha do tempo
the-movie-has-no-frames = O vídeo não tem quadros
the-picture-has-no-size = A imagem não tem dimensões
import-movie = Importar vídeo { $name }
not-an-animation-folder = Esta pasta não é uma pasta de animação
only-cels-of-this-animation-folder = Uma faixa mostra apenas as células da própria pasta de animação: mova primeiro a camada para essa pasta

## anim_ui.rs

name-cel = Nomear célula
canvas-has-timeline-timeline-palette-edits = Esta tela tem uma linha do tempo: edite-a na paleta Linha do tempo
animation-folder = Pasta de animação { $value }
new-animation-cel = Nova célula de animação
make-timeline-pick-layer-first = Primeiro, crie uma linha do tempo e selecione uma camada
insert-frame = Inserir quadro
delete-frame = Excluir quadro
go-frame-cel-give-light-table = Vá até um quadro com uma célula para atribuir uma mesa de luz
pick-layer-trace-layer-palette-then = Selecione a camada a ser traçada na paleta Camadas e, em seguida, registre-a
layer-cels-light-table-already = Essa camada já está na mesa de luz desta célula
make-timeline-first-animation-timeline-new = Primeiro, crie uma linha do tempo: Animação, Linha do tempo, Nova linha do tempo
cel = Célula
export-animation-cels = Exportar células da animação
animation = Animação
animated-gif = GIF animado
motion-jpeg-avi-video = Vídeo Motion JPEG AVI
export-animation = Exportar animação
frames-kib = { $count } quadros, { $value } KiB
cannot-export-the-movie = Não foi possível exportar o vídeo: { $error }
cannot-export-the-animation = Não foi possível exportar a animação: { $error }
frame = Quadro
cannot-export-frame = Não foi possível exportar o quadro { $value }: { $error }
exported-frames-to = { $count } quadros exportados para { $dir }
new-timeline-2 = Nova linha do tempo
new-animation-folder = Nova pasta de animação
new-animation-cel-2 = Nova célula de animação
specify-cel-show-current-layer-frame = Especificar célula: mostrar a camada atual a partir deste quadro
delete-key-frame = Excluir o quadro-chave deste quadro
insert-a-frame-here = Inserir um quadro aqui
delete-this-frame = Excluir este quadro
onion-skin = Papel vegetal
first-frame = Primeiro quadro
previous-frame = Quadro anterior
stop = Parar
play = Reproduzir
next-frame = Próximo quadro
last-frame = Último quadro
loop = Repetir
fps = { " " }qps
frame-rate = Taxa de quadros
frames = { " " }quadros
length-of-the-timeline = Duração da linha do tempo
timeline-length = Duração da linha do tempo
show-the-current-layer-here = Mostrar a camada atual aqui
blank-from-here = Deixar em branco a partir daqui
muted = { " "}(sem áudio)
move-audio = Mover áudio
unmute = Ativar som
mute = Silenciar
unmute-audio = Ativar áudio
mute-audio = Silenciar áudio
delete-audio-track = Excluir faixa de áudio

## brush.rs

none = Nenhum
weak = Fraco
medium = Médio
strong = Forte
specify-length = Especificar comprimento
by-percentage = Por porcentagem
fade = Esmaecer

## camera.rs

new-camera-folder = Nova pasta de câmera
camera = Câmera { $value }
camera-keyframe = Quadro-chave da câmera
delete-camera-keyframe = Excluir quadro-chave da câmera

## canvas.rs

picture = Imagem
close-picture-stays-your-project = Fechar (a imagem permanece no projeto)
save = Salvar
save-as-ellipsis = Salvar como...
close = Fechar
new-ctrl-n = Novo (Ctrl+N)
no-canvas-is-open = Nenhuma tela está aberta
pictures-you-make-here-are-saved = As imagens criadas aqui são salvas no seu projeto Auro Artistic Studio
new-ellipsis = Novo...
open-ellipsis = Abrir...
cannot-be-moved = Não é possível mover { $name }
object-picks-vector-lines-pick-vector = A ferramenta Objeto seleciona linhas vetoriais: escolha uma camada vetorial
not-vector-layer-correct-line-works = { $name } não é uma camada vetorial: Correção de linha funciona com linhas vetoriais
arrives-later-sue-paint = { $label } estará disponível em uma versão futura do Auro Artistic Studio Paint
no-dust-that-small-there = Não há poeira tão pequena nesse local
remove-dust = Remover poeira
deselect = Desmarcar seleção
invert-selected-area = Inverter área selecionada
expand-selected-area = Expandir área selecionada
shrink-selected-area = Reduzir área selecionada
clear = Limpar
clear-outside-selection = Limpar fora da seleção
fill = Preencher
scale-rotate = Dimensionar/Girar
crop = Cortar
create-special-ruler = Criar régua especial
move-lines = Mover linhas
create-ruler = Criar régua
move-ruler = Mover régua
move-layer = Mover camada
gradient = Gradiente
puppet-warp = Deformação de marionete
click-to-put-pins = Clique para colocar pinos
n-1-pin = 1 pino
pins = { $count } pinos
reset = Redefinir
take-every-pin-away = Remover todos os pinos
cancel = Cancelar
zoom-out = Diminuir zoom
zoom-in = Aumentar zoom
rotate-left = Girar para a esquerda
rotate-right = Girar para a direita
reset-rotation = Redefinir rotação
flip = Inverter
flip-view-left-right = Espelhar a visualização horizontalmente
fit = Ajustar
