; Lake: what can be done with one background, and an interrupt on every line.
;
; Four ranges of hills go by at four speeds, because each line's told how far
; across to be. The sky's one colour, changed 144 times on its way down. And the
; lake's the same hills again, upside down: each of its lines is told to be one
; from above, and is pushed to and fro. The pad flies the balloon, and Run stops
; the wind.

        .title "LAKE"
        .include "lib/start.inc"
        .include "lib/music.inc"

HILLS   = $1800             ; four ranges, 64 characters each
SUN     = $4000             ; two halves, 32 by 64
BALLOON = $4400
SHORE   = 144               ; the line the lake starts at

        .zp
Wind    .ds 1               ; 0 if it's stopped
Far     .ds 8               ; how far each range has gone, nearest last
Part    .ds 4               ; and in 256ths
Line    .ds 1               ; the next line there'll be
Wave    .ds 1
AtX     .ds 2
AtY     .ds 2
Drift   .ds 1
Count   .ds 1
        .bss
AcrossL .ds 224             ; what each line's told
AcrossH .ds 224

        .code
Main:   load HILLS, Hills1, 2048
        load HILLS+$400, Hills2, 2048
        load HILLS+$800, Hills3, 2048
        load HILLS+$C00, Hills4, 2048
        load SUN, Sun, 2048
        load BALLOON, Balloon, 2048

        ; Rows 2 to 17 are the hills: sixteen across, four times over.
        vram 2*64
        lda #LOW(HILLS/16)
        sta <Ink
        lda #HIGH(HILLS/16)|$10
        sta <Text
        lda #4
        sta <Count
.range: cly
.row:   ldx #64
.column: txa
        eor #$3F
        inc a
        and #15
        clc
        adc <Ink
        sta VDCL
        lda <Text
        adc #0
        sta VDCH
        dex
        bne .column
        clc                 ; the next row of it's sixteen on
        lda <Ink
        adc #16
        sta <Ink
        lda <Text
        adc #0
        sta <Text
        iny
        cpy #4
        bne .row
        clc                 ; and the next range has its own colours
        lda <Text
        adc #$10
        sta <Text
        dec <Count
        bne .range

        colours 272, SunColours, 16
        colours 288, BalloonColours, 32
        lda #150
        sta <AtX
        lda #30
        sta <AtY
        lda #1
        sta <Wind
        jsr Tables
        jsr MusicStart
        jsr Show

Loop:   jsr Wait
        lda <Pressed
        stz <Pressed
        and #RUN_
        beq .wind
        lda <Wind
        eor #1
        sta <Wind
.wind:  jsr Blow
        jsr Tables
        jsr NoSprites
        jsr Fly
        ; The sun, behind the hills
        stz <SpriteX+1
        stz <SpriteY+1
        lda #40
        sta <SpriteX
        lda #14
        sta <SpriteY
        sprite_ SUN, $31, 1
        jsr Behind
        clc
        lda <SpriteX
        adc #32
        sta <SpriteX
        sprite_ SUN+$200, $31, 1
        jsr Behind
        bra Loop
; Puts the last sprite behind the background.
Behind: sec
        lda <Next
        sbc #2
        sta <Text
        lda <Next+1
        sbc #0
        sta <Text+1
        lda #1
        sta [Text]
        rts

; Each range goes at its own speed: 256ths of a dot a frame.
Blow:   inc <Wave
        lda <Wind
        beq .out
        clx
        cly
.range: clc
        lda <Part,x
        adc .speeds,x
        sta <Part,x
        lda .whole,x
        phx
        sxy
        adc <Far,x
        sta <Far,x
        bcc .low
        inc <Far+1,x
.low:   sxy
        plx
        iny
        iny
        inx
        cpx #4
        bne .range
.out:   rts
.speeds: .db $30, $70, $00, $80
.whole: .db 0, 0, 1, 2

; The balloon goes where it's flown, or drifts.
Fly:    lda <Held
        and #UP_|DOWN_|LEFT_|RIGHT_
        bne .flown
        lda <Frame
        and #3
        bne .still
        inc <Drift
        ldx <Drift
        lda Sine,x
        bmi .left
        cmp #64
        bcc .still
        inc <AtX
        bra .still
.left:  cmp #$C0
        bcs .still
        dec <AtX
        bra .still
.flown: bbr4 <Held, .down
        lda <AtY
        beq .down
        dec <AtY
.down:  bbr6 <Held, .right
        lda <AtY
        cmp #150
        bcs .right
        inc <AtY
.right: bbr5 <Held, .west
        lda <AtX
        cmp #190
        bcs .west
        inc <AtX
.west:  bbr7 <Held, .still
        lda <AtX
        beq .still
        dec <AtX
.still: lda <Wave           ; up and down a little, whatever it does
        tax
        lda Sine,x
        cmp #$80
        ror a
        cmp #$80
        ror a
        cmp #$80
        ror a
        cmp #$80
        ror a
        clc
        adc <AtY
        bpl .there          ; (not off the top)
        cmp #200
        bcc .there
        cla
.there: sta <SpriteY
        stz <SpriteY+1
        lda <AtX
        sta <SpriteX
        stz <SpriteX+1
        sprite_ BALLOON, $31, 2
        clc
        lda <SpriteX
        adc #32
        sta <SpriteX
        bcc .half
        inc <SpriteX+1
.half:  sprite_ BALLOON+$200, $31, 2
        rts

; How far across each line is: its range's, and in the lake a wave as well.
Tables: clx
.hill:  ldy Range,x
        lda Far,y
        sta AcrossL,x
        lda Far+1,y
        sta AcrossH,x
        inx
        cpx #SHORE
        bne .hill
.lake:  txa
        asl a
        asl a
        asl a
        clc
        adc <Wave
        adc <Wave
        tay
        lda Sine,y
        cpx #SHORE+24       ; bigger as it's nearer
        bcs .near
        cmp #$80
        ror a
.near:  cmp #$80
        ror a
        cmp #$80
        ror a
        cmp #$80
        ror a
        cmp #$80
        ror a
        cmp #$80
        ror a
        ldy Range,x
        pha
        clc
        adc Far,y
        sta AcrossL,x
        cla
        adc Far+1,y
        sta AcrossH,x
        pla
        bpl .on
        dec AcrossH,x
.on:    inx
        cpx #224
        bne .lake
        rts

; The top of the picture: line 0's as it should be, and then there's one every line.
Blank:  vreg 7, 0
        lda AcrossL
        sta VDCL
        lda AcrossH
        sta VDCH
        vreg 8, 0
        vreg 6, 64
        stz <Line
        stz COLOUR
        stz COLOUR+1
        lda Sky
        sta COLOURL
        lda Sky+1
        sta COLOURH
        colours 17, Hills1Colours+2, 30
        colours 33, Hills2Colours+2, 30
        colours 49, Hills3Colours+2, 30
        colours 65, Hills4Colours+2, 30
        rts

Raster: ldx <Line
        inx
        stx <Line
        st0 #8              ; (down has to be first: that's settled sooner)
        lda Down,x
        sta VDCL
        st2 #0
        st0 #7
        lda AcrossL,x
        sta VDCL
        lda AcrossH,x
        sta VDCH
        stz COLOUR
        stz COLOUR+1
        lda SkyL,x
        sta COLOURL
        lda SkyH,x
        sta COLOURH
        cpx #223
        bcs .last
        st0 #6              ; and again on the next
        txa
        clc
        adc #64
        sta VDCL
        cla
        adc #0
        sta VDCH
        ; Everything's darker in the water. There's only time for one range's colours on each line, so it's the nearest first.
.last:  cpx #SHORE-1
        beq .shore
        cpx #SHORE
        beq .third
        cpx #SHORE+1
        beq .second
        cpx #SHORE+2
        beq .first
        rts
.shore: colours 65, Hills4Deep+2, 30
        rts
.third: colours 49, Hills3Deep+2, 30
        rts
.second: colours 33, Hills2Deep+2, 30
        rts
.first: colours 17, Hills1Deep+2, 30
        rts

; Which range each line's in, as somewhere in Far; and the lake's lines go back up from the shore, two at a time every third.
Range:  .tabb 144, (i > 47) * 2 + (i > 79) * 2 + (i > 111) * 2
        .tabb 80, (((143 - i * 7 / 4) > 47) + ((143 - i * 7 / 4) > 79) + ((143 - i * 7 / 4) > 111)) * 2
Down:   .tabb 144, i - 1 + (i == 0)
        .tabb 80, 142 - i * 7 / 4

; The sky, from blue to gold; and in the lake it's the other way up, and darker. Each colour's green, red and blue, three bits of each.
Sky:
SkyL:   .tabb 60, LOW(((i * 5 / 59) << 6) | ((1 + i * 6 / 59) << 3) | (4 - (i > 36) - (i > 50)))
        .tabb 84, LOW((5 << 6) | (7 << 3) | 2)
        .tabb 48, LOW((2 << 6) | (3 << 3) | 2)
        .tabb 32, LOW((((31 - i) * 2 / 31) << 6) | (((31 - i) * 3 / 31) << 3) | 2 + (i > 12))
SkyH:   .tabb 60, HIGH((i * 5 / 59) << 6)
        .tabb 84, 1
        .tabb 80, 0

; The tune: slow, and mostly chords
Song:   .db 11
        .dw Air, Low, High, Middle, 0, Shore
Air:    .db 0, 29, 5, $EE
        .db D5,3, F5,1, A5,4, G5,3, F5,1, E5,4, F5,3, E5,1, D5,2, C5,2, D5,6, 0,2
        .db D5,3, F5,1, A5,4, C6,3, A5,1, G5,4, As5,2, A5,2, G5,2, E5,2, F5,6, 0,2
        .db $FF
Low:    .db 1, 31, 9, $FF
        .db D3,4, A3,4, C3,4, G3,4, As2,4, F3,4, D3,4, A3,4
        .db D3,4, A3,4, F2,4, C3,4, G2,4, C3,4, F2,4, C3,4
        .db $FF
High:   .db 0, 20, 4, $4E
        .db 0,1, A4,1, D5,1, F5,1, 0,1, F5,1, D5,1, A4,1, 0,1, G4,1, C5,1, E5,1, 0,1, E5,1, C5,1, G4,1
        .db 0,1, F4,1, As4,1, D5,1, 0,1, D5,1, As4,1, F4,1, 0,1, A4,1, D5,1, F5,1, 0,1, F5,1, D5,1, A4,1
        .db $FF
Middle: .db 0, 18, 12, $E4
        .db F4,8, E4,8, D4,8, F4,8, F4,8, A4,8, As4,4, G4,4, A4,8
        .db $FF
Shore:  .db 4, 9, 6, $AA
        .db 28,6, 0,2, 27,5, 0,3
        .db $FF

        .data
        .bank 1
        .org $4000
        .include "lib/lake.inc"
        .bank 5
        .org $4000
        .include "lib/font.inc"
