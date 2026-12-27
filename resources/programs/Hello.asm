; Hello: the smallest of the three. A pattern that slides, four letters and a
; ball that bounce, and a tune. The pad pushes the pattern; I changes its colours.

        .title "HELLO"
        .include "lib/start.inc"
        .include "lib/music.inc"

LETTERS = $4000             ; H, E, L and O, 32 by 32 each
BALL    = LETTERS + $400
TILES   = $1800             ; the pattern: four across, four down
WORDS   = 32 * 64           ; the bottom half of the background, which doesn't slide

        .zp
Slide   .ds 2               ; where the pattern's got to,
SlideY  .ds 2
Go      .ds 1               ; how it's going
GoY     .ds 1
Turn    .ds 1               ; how far round the letters are
BallX   .ds 2
BallY   .ds 2
BallGo  .ds 1
Fall    .ds 2               ; how fast it's falling, in 256ths
BallPart .ds 1
Hue     .ds 1
Which   .ds 1

        .code
Main:   vreg 9, $50         ; 64 by 64
        load TILES, Weave, 512
        ; The pattern, all over the top half
        vram 0
        ldy #0
.row:   ldx #64
.column: tya                ; (rows of four, and four of those)
        and #3
        asl a
        asl a
        sta <Which
        txa
        eor #3
        inc a
        and #3
        ora <Which
        ora #LOW(TILES / 16)
        sta VDCL
        lda #HIGH(TILES / 16)
        sta VDCH
        dex
        bne .column
        iny
        cpy #32
        bne .row
        ; And under it a plain part with the words on
        ldx #8
        cly
.plain: st1 #0              ; a space
        st2 #$11
        dey
        bne .plain
        dex
        bne .plain
        print 6, 33, 1, Words

        load LETTERS, LetterH, 512
        load LETTERS+$100, LetterE, 512
        load LETTERS+$200, LetterL, 512
        load LETTERS+$300, LetterO, 512
        load BALL, Ball, 512
        colours 0, WeaveColours, 22
        colours 16, InkColours, 6
        colours 256, LetterColours, 32
        colours 272, BallColours, 32

        lda #1
        sta <Go
        sta <GoY
        lda #40
        sta <BallX
        lda #1
        sta <BallGo
        jsr MusicStart
        vreg 6, 64+199      ; the words don't slide
        jsr Show

Loop:   jsr Wait
        jsr NoSprites
        jsr Push
        jsr Letters
        jsr Bounce
        inc <Turn
        inc <Turn
        bra Loop

; The pad pushes the pattern, one way or another.
Push:   lda <Pressed
        stz <Pressed
        and #I_
        beq .same
        lda <Hue            ; the next colours
        inc a
        and #3
        sta <Hue
.same:  lda <Held
        bbr5 <Held, .left
        lda #3
        sta <Go
.left:  bbr7 <Held, .up
        lda #-3
        sta <Go
.up:    bbr4 <Held, .down
        lda #-2
        sta <GoY
.down:  bbr6 <Held, .slide
        lda #2
        sta <GoY
.slide: clc
        lda <Go
        adc <Slide
        sta <Slide
        clc
        lda <GoY
        adc <SlideY
        sta <SlideY
        rts

; Four letters, each a little behind the last.
Letters:
        clx
.letter: stx <Which
        txa
        asl a
        asl a
        asl a
        asl a
        eor #$FF
        sec
        adc <Turn
        tay
        lda Sine,y          ; from -127 to 127: an eighth of it's enough
        cmp #$80
        ror a
        cmp #$80
        ror a
        cmp #$80
        ror a
        clc
        adc #72
        sta <SpriteY
        stz <SpriteY+1
        lda .across,x
        sta <SpriteX
        stz <SpriteX+1
        lda .shapes,x
        sta <Shape
        lda #HIGH(LETTERS/32)
        sta <Shape+1
        lda #$80
        sta <Kind
        lda #$11
        sta <Kind+1
        jsr Sprite
        ldx <Which
        inx
        cpx #5
        bne .letter
        rts
.across: .db 48, 80, 112, 144, 176
.shapes: .db 0, 8, 16, 16, 24

; The ball, which goes to and fro and falls.
Bounce: clc
        lda <BallGo
        adc <BallX
        sta <BallX
        cmp #8
        beq .turn
        cmp #216
        bne .fall
.turn:  lda <BallGo
        eor #$FF
        inc a
        sta <BallGo
.fall:  clc
        lda <Fall
        adc #40
        sta <Fall
        lda <Fall+1
        adc #0
        sta <Fall+1
        clc
        lda <BallPart
        adc <Fall
        sta <BallPart
        lda <BallY
        adc <Fall+1
        sta <BallY
        cmp #168            ; the ground
        bcc .draw
        cmp #200
        bcs .draw           ; (over the top)
        lda #168
        sta <BallY
        stz <BallPart
        lda #$F9            ; and up it goes, always as high
        sta <Fall+1
        lda #$40
        sta <Fall
.draw:  tii BallX, SpriteX, 4
        sprite_ BALL, $11, 1
        rts

; What's done while the beam goes back up
Blank:  vreg 7, 0
        lda <Slide
        sta VDCL
        st2 #0
        vreg 8, 0
        lda <SlideY
        and #31             ; (it's the same again every 32)
        sta VDCL
        st2 #0
        stz COLOUR
        stz COLOUR+1
        lda <Hue
        asl a
        tax
        lda .hues,x
        sta <Text
        lda .hues+1,x
        sta <Text+1
        cly
.colour: lda [Text],y
        sta COLOURL
        iny
        lda [Text],y
        sta COLOURH
        iny
        cpy #22
        bne .colour
        rts
.hues:  .dw WeaveColours, Blues, Greens, Night

; It's got as far as the words: they stay where they are.
Raster: st0 #7
        st1 #0
        st2 #0
        st0 #8
        st1 #LOW(32*8)
        st2 #HIGH(32*8)
        rts

Words:  .db "HELLO FROM MACPCE", 0
Blues:  .rgb $E0E8F0, $E0E8F0, $D0DCEC, $C0D0E8, $B0C4E4, $A0B8E0, $E0E8F0, $C8D8F0, $A8C4F0, $88B0F0, $68A0F0
Greens: .rgb $E8F0E0, $E8F0E0, $DCE8D0, $D0E0C0, $C4D8B0, $B8D0A0, $E8F0E0, $D0E8C0, $B0D8A0, $90C880, $70B860
Night:  .rgb $181028, $181028, $201838, $282048, $302858, $383068, $181028, $302050, $483078, $6040A0, $7850C8

; The tune
Song:   .db 7
        .dw Melody, Second, Bass, Chords, 0, Drum
Melody: .db 1, 26, 3, $EF
        .db E5,2, G5,2, C6,3, B5,1, A5,2, G5,2, E5,4
        .db F5,2, A5,2, C6,3, D6,1, B5,2, G5,2, D5,4
        .db E5,2, G5,2, C6,3, D6,1, E6,2, D6,2, C6,4
        .db A5,2, C6,2, B5,2, G5,2, C6,6, 0,2
        .db $FF
Second: .db 2, 17, 3, $5C
        .db 0,2, E4,2, 0,2, E4,2, 0,2, E4,2, 0,2, E4,2
        .db 0,2, F4,2, 0,2, F4,2, 0,2, G4,2, 0,2, G4,2
        .db 0,2, E4,2, 0,2, E4,2, 0,2, A4,2, 0,2, A4,2
        .db 0,2, F4,2, 0,2, G4,2, 0,2, E4,2, 0,2, E4,2
        .db $FF
Bass:   .db 0, 31, 4, $FF
        .db C3,3, C3,1, G2,4, A2,3, A2,1, E2,4
        .db F2,3, F2,1, C3,4, G2,3, G2,1, D3,4
        .db C3,3, C3,1, G2,4, A2,3, A2,1, E3,4
        .db F2,3, F2,1, G2,4, C3,3, G2,1, C3,4
        .db $FF
Chords: .db 0, 16, 6, $C7
        .db G4,8, C5,8, A4,8, B4,8, G4,8, C5,8, A4,4, B4,4, G4,8
        .db $FF
Drum:   .db 4, 20, 1, $CC
        .db 4,2, 20,1, 24,1, 12,2, 22,2
        .db $FF

        .data
        .bank 1
        .org $4000
        .include "lib/hello.inc"
        .bank 5
        .org $4000
        .include "lib/font.inc"
