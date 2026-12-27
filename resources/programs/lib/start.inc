; What each of these programs starts with: the machine set up, a frame's worth
; of waiting, the pad, sprites and writing. Bring it in first: then the program
; has `Main`, which it goes to with nothing showing; `Blank`, which is called
; while the beam goes back up; and `Raster`, for when it reaches a line that's
; been asked about.

VDC     = $0000             ; which register,
VDCL    = $0002             ; and what's to go in it
VDCH    = $0003
VCE     = $0400
COLOUR  = $0402
COLOURL = $0404
COLOURH = $0405
PAD     = $1000

I_      = $01               ; bits of Held and Pressed
II_     = $02
SELECT_ = $04
RUN_    = $08
UP_     = $10
RIGHT_  = $20
DOWN_   = $40
LEFT_   = $80

; vreg REGISTER, VALUE
vreg    .macro
        lda #\1
        sta <Register
        sta VDC
        lda #LOW(\2)
        sta VDCL
        lda #HIGH(\2)
        sta VDCH
        .endm
; vram ADDRESS: what's written next goes there, and on.
vram    .macro
        vreg 0, \1
        lda #2
        sta <Register
        sta VDC
        .endm
; load ADDRESS, FROM, BYTES: into video memory
load    .macro
        vram \1
        tia \2, VDCL, \3
        .endm
; colours FIRST, FROM, BYTES
colours .macro
        lda #LOW(\1)
        sta COLOUR
        lda #HIGH(\1)
        sta COLOUR+1
        tia \2, COLOURL, \3
        .endm
; print COLUMN, ROW, PALETTE, TEXT (which ends with a 0)
print   .macro
        vram \2 * 64 + \1
        lda #\3 * 16 + 1
        sta <Ink
        lda #LOW(\4)
        sta <Text
        lda #HIGH(\4)
        sta <Text+1
        jsr Print
        .endm

        .zp
Register .ds 1              ; which of the video chip's registers is chosen
Control .ds 2               ; what's in the one that turns things on
Frame   .ds 1               ; one more each frame
Held    .ds 1               ; what's held on the pad, and what's only just been
Pressed .ds 1
Ink     .ds 1
Text    .ds 2
Next    .ds 2               ; where the next sprite goes
SpriteX .ds 2
SpriteY .ds 2
Shape   .ds 2
Kind    .ds 2
        .bss
Sprites .ds 512

        .bank 0
        .org $E000
Start:  sei
        csh
        cld
        ldx #$FF
        txs
        txa
        tam #0              ; the hardware, and memory
        lda #$F8
        tam #1
        lda #1              ; and up to 32K of what's in the program, from $4000
        tam #2
        inc a
        tam #3
        inc a
        tam #4
        inc a
        tam #5
        stz $2000
        tii $2000, $2001, $1FFF
        lda #5
        sta $1402           ; only the video chip may interrupt
        stz $1403
        lda #4
        sta VCE
        clx
.set:   lda .video,x
        cmp #$FF
        beq .wipe
        sta VDC
        inx
        lda .video,x
        sta VDCL
        inx
        lda .video,x
        sta VDCH
        inx
        bra .set
.wipe:  vram 0
        ldx #$80
        cly
.word:  st1 #0
        st2 #0
        dey
        bne .word
        dex
        bne .word
        stz COLOUR
        stz COLOUR+1
        ldx #2
.black: stz COLOURL
        stz COLOURH
        dey
        bne .black
        dex
        bne .black
        ; The letters are characters $100 and on.
        tma #6
        pha
        lda #BANK(Font)
        tam #6
        load $1000, Font&$1FFF|$C000, 59*32
        pla
        tam #6
        lda #$0D            ; interrupts, for a line and for the end of the frame
        sta <Control
        jsr NoSprites
        jmp Main
; 256 across and 224 down, and a background of 64 by 32
.video: .db 5, 0, 0,  6, 0, 0,  7, 0, 0,  8, 0, 0,  9, $10, 0,  $0A, 2, 2,  $0B, $1F, 4
        .db $0C, 2, $17,  $0D, $DF, 0,  $0E, 3, 0,  $0F, $10, 0,  $13, 0, $7F,  $FF

; Shows everything, and lets the interrupts in.
Show:   lda #$CC
        sta <Control
        st0 #5
        sta VDCL
        st2 #0
        lda <Register
        sta VDC
        cli
; Waits for the next frame.
Wait:   lda <Frame
.same:  cmp <Frame
        beq .same
        rts

Irq1:   pha
        phx
        phy
        lda VDC             ; why?
        pha
        and #$04
        beq .blank
        jsr Raster
.blank: pla
        and #$20
        beq .done
        load $7F00, Sprites, 512
        jsr Blank
        jsr ReadPad
        jsr Music
        inc <Frame
.done:  lda <Register
        sta VDC
        ply
        plx
        pla
        rti

ReadPad:
        lda #1
        sta PAD
        lda #3
        sta PAD
        lda #1
        sta PAD
        pha
        pla
        nop
        lda PAD             ; directions,
        asl a
        asl a
        asl a
        asl a
        sta <Text
        stz PAD
        pha
        pla
        nop
        lda PAD             ; and buttons, which are 0 when they're held
        and #$0F
        ora <Text
        eor #$FF
        tax
        eor <Held
        stx <Held
        and <Held
        ora <Pressed        ; (whoever looks at it clears it)
        sta <Pressed
        rts

; Writes from Text, with the letters' high byte in Ink.
Print:  cly
.next:  lda [Text],y
        beq .done
        sec
        sbc #32
        sta VDCL
        lda <Ink
        sta VDCH
        iny
        bra .next
.done:  rts

; None of them, to start with: all above the top. (One tii would do it, but nothing can interrupt those, and a line might be waiting.)
NoSprites:
        clx
.away:  stz Sprites,x
        stz Sprites+1,x
        stz Sprites+256,x
        stz Sprites+257,x
        txa
        clc
        adc #8
        tax
        bne .away
        lda #LOW(Sprites)
        sta <Next
        lda #HIGH(Sprites)
        sta <Next+1
        rts
; One more: Shape is where it is in video memory, over 32. Kind is its size, whether it's turned, and its colours.
Sprite: lda <Next+1
        cmp #HIGH(Sprites+512)
        bcs .full
        cly
        clc
        lda <SpriteY
        adc #64
        sta [Next],y
        iny
        lda <SpriteY+1
        adc #0
        sta [Next],y
        iny
        clc
        lda <SpriteX
        adc #32
        sta [Next],y
        iny
        lda <SpriteX+1
        adc #0
        sta [Next],y
        iny
        lda <Shape
        sta [Next],y
        iny
        lda <Shape+1
        sta [Next],y
        iny
        lda <Kind
        sta [Next],y
        iny
        lda <Kind+1
        sta [Next],y
        clc
        lda <Next
        adc #8
        sta <Next
        bcc .full
        inc <Next+1
.full:  rts
; sprite SHAPE (where it is in video memory), SIZE ($00 is 16 by 16, $11 32 by 32, $31 32 by 64), COLOURS
sprite_ .macro
        lda #LOW((\1) / 32)
        sta <Shape
        lda #HIGH((\1) / 32)
        sta <Shape+1
        lda #$80 | \3
        sta <Kind
        lda #\2
        sta <Kind+1
        jsr Sprite
        .endm

; A sine for anything that wants one: 256 steps, from -127 to 127.
Sine:   .sine 256, 127
