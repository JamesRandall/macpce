; Firefly: a small game. The directions fly, and I or II throws sparks: hold it.
; Moths come out of the dark, and after every sixteen their queen does.
; Run begins; until then, it plays by itself.
;
; The best score's kept in the backup memory, along with everybody else's.

        .title "FIREFLY"
        .include "lib/start.inc"
        .include "lib/music.inc"

STARS   = $1800             ; 128 characters,
MOON    = STARS + $800      ; 16,
GRASS   = MOON + $100       ; and three rows of grass, 64 each
FLY     = $4000             ; the sprites
MOTH    = FLY + $100
SPARK   = MOTH + $200
HEART   = SPARK + $40
BURST   = FLY + $400         ; (big ones have to start where a big one could)
QUEEN   = FLY + $800
INK     = 5

SPARKS  = 6                 ; as many as there can be at once
MOTHS   = 8
BURSTS  = 6

        .zp
Playing_ .ds 1              ; 0 when it's playing by itself
FlyX    .ds 1
FlyY    .ds 1
Lives   .ds 1
Safe    .ds 1               ; frames that nothing can hurt it for
Score   .ds 3               ; the last two figures first
Best    .ds 3
Level_  .ds 1
Kills   .ds 1               ; till there's a queen
Cool    .ds 1               ; till there's another spark
NextMoth .ds 1
Seed    .ds 2
Tick    .ds 1
Sky     .ds 2               ; how far things have gone by, nearer ones faster
Rows    .ds 6
Split   .ds 1
Which   .ds 1
QueenX  .ds 2
QueenY  .ds 1
QueenHits .ds 1             ; 0 if there isn't one
QueenHurt .ds 1
Points  .ds 1
Over    .ds 1               ; frames it's been over for
Entry   .ds 2
        .bss
SparkX  .ds SPARKS          ; 0 if it isn't there
SparkY  .ds SPARKS
MothX   .ds MOTHS           ; (32 along from where it is)
MothXH  .ds MOTHS
MothY   .ds MOTHS
MothPart .ds MOTHS          ; how far up and down it's got, and by how much
MothSize .ds MOTHS
MothOn  .ds MOTHS
MothAt  .ds MOTHS           ; where that puts it
BurstX  .ds BURSTS
BurstY  .ds BURSTS
BurstOn .ds BURSTS

        .code
Main:   load STARS, Stars, 4096
        load MOON, Moon, 512
        load GRASS, BladesFar, 2048
        load GRASS+$400, BladesMiddle, 2048
        load GRASS+$800, BladesNear, 2048
        load FLY, Firefly1, 512
        load MOTH, Moth1, 1024
        load SPARK, Spark, 128
        load HEART, Heart, 128
        load BURST, Burst1, 1536
        load QUEEN, Queen1, 4096
        colours 0, StarColours, 16
        colours 32, GrassFar, 16
        colours 48, GrassMiddle, 16
        colours 64, GrassNear, 16
        colours INK*16, InkColours, 6
        colours 256, FireflyColours, 32
        colours 272, MothColours, 32
        colours 288, QueenColours, 32
        colours 304, BurstColours, 32

        ; Two lines for the score, fourteen of stars, and twelve of grass
        vram 0
        ldx #128
.top:   st1 #0
        st2 #INK*16+1
        dex
        bne .top
        lda #LOW(STARS/16)
        sta <Ink
        lda #HIGH(STARS/16)
        sta <Text
        ldy #8
        jsr Across
        lda #LOW(STARS/16)
        sta <Ink
        lda #HIGH(STARS/16)
        sta <Text
        ldy #6
        jsr Across
        lda #LOW(GRASS/16)
        sta <Ink
        lda #HIGH(GRASS/16)|$20
        sta <Text
        ldy #4
        jsr Across
        lda #$30|HIGH(GRASS/16)
        sta <Text
        ldy #4
        jsr Across
        lda #$40|HIGH(GRASS/16)
        sta <Text
        ldy #4
        jsr Across
        ; The moon: four by four
        clx
.moon:  phx
        txa
        and #3
        clc
        adc #LOW(4*64+22)
        sta <Text
        txa
        and #12
        asl a
        asl a
        asl a
        asl a
        clc
        adc <Text
        pha
        txa
        and #12
        lsr a
        lsr a
        lsr a
        lsr a
        clc
        adc #HIGH(4*64+22)
        tax
        pla
        jsr Put
        plx
        txa
        clc
        adc #LOW(MOON/16)
        sta VDCL
        lda #HIGH(MOON/16)
        adc #0
        sta VDCH
        inx
        cpx #16
        bne .moon

        lda #$4D
        sta <Seed
        lda #$A1
        sta <Seed+1
        jsr FindBest
        jsr Title
        jsr MusicStart
        jsr Show

Loop:   jsr Wait
        inc <Tick
        jsr Words
        jsr NoSprites
        jsr Pad
        jsr Hearts
        jsr Fly
        jsr Throw
        jsr Bursts
        jsr Queen
        jsr Moths
        jsr Slide
        bra Loop

; Y rows of a picture that's sixteen characters across, over and over.
Across: ldx #64
.one:   txa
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
        bne .one
        clc
        lda <Ink
        adc #16
        sta <Ink
        bcc .low
        inc <Text
.low:   dey
        bne Across
        rts
; What's written next goes to A and X.
Put:    pha
        stz <Register
        st0 #0
        pla
        sta VDCL
        stx VDCH
        lda #2
        sta <Register
        sta VDC
        rts

; A number from 0 to 255, near enough by chance
Chance: lda <Seed
        asl a
        rol <Seed+1
        bcc .no
        eor #$2D
.no:    sta <Seed
        eor <Seed+1
        rts

; Back to how it is before a game.
Title:  stz <Playing_
Fresh:  lda #40
        sta <FlyX
        lda #90
        sta <FlyY
        lda #3
        sta <Lives
        stz <Score
        stz <Score+1
        stz <Score+2
        stz <Level_
        stz <QueenHits
        stz <Over
        lda #16
        sta <Kills
        lda #90
        sta <Safe
        sta <NextMoth
        clx
.none:  stz MothOn,x
        inx
        cpx #MOTHS
        bne .none
        clx
.dark:  stz SparkX,x
        stz BurstOn,x
        inx
        cpx #SPARKS
        bne .dark
        rts

; What it says, once a frame while the beam's still going up. (So nothing's drawn half changed.)
Words:  print 1, 1, INK, .score
        lda <Score+2
        jsr Figures
        lda <Score+1
        jsr Figures
        lda <Score
        jsr Figures
        lda <Over
        beq *+5
            jmp .over
        lda <Playing_
        beq *+5
            jmp .none
        print 12, 9, INK, .name
        lda <Tick
        and #$20
        beq .off
        print 9, 13, INK, .run
        bra .best
.off:   print 9, 13, INK, .blank
.best:  print 14, 1, INK, .top
        lda <Best+2
        jsr Figures
        lda <Best+1
        jsr Figures
        lda <Best
        jmp Figures
.over:  print 11, 9, INK, .over_
        rts
.none:  rts
.score: .db "SCORE ", 0
.name:  .db "FIREFLY", 0
.run:   .db "PRESS RUN", 0
.blank: .db "         ", 0
.top:   .db "BEST ", 0
.over_: .db "GAME OVER", 0
Figures: pha
        lsr a
        lsr a
        lsr a
        lsr a
        jsr .one
        pla
        and #15
.one:   clc
        adc #16
        sta VDCL
        st2 #INK*16+1
        rts
; Puts the stars back under the words.
Unsay:  lda #LOW(9*64)
        ldx #HIGH(9*64)
        jsr Put
        lda #LOW(STARS/16+7*16)
        sta <Ink
        lda #HIGH(STARS/16)
        sta <Text
        ldy #1
        jsr Across
        lda #LOW(13*64)
        ldx #HIGH(13*64)
        jsr Put
        lda #LOW(STARS/16+3*16)
        sta <Ink
        lda #HIGH(STARS/16)
        sta <Text
        ldy #1
        jsr Across
        print 14, 1, INK, .blank
        rts
.blank: .db "           ", 0

; Whoever's flying it
Pad:    lda <Over
        beq .on
        inc <Over
        bne .nobody
        jmp Title
.nobody: stz <Held
        rts
.on:    lda <Pressed
        stz <Pressed
        and #RUN_
        beq .same
        lda <Playing_
        bne .same
        jsr Fresh
        inc <Playing_
        jsr Unsay
.same:  lda <Playing_
        beq .itself
        rts
.itself: lda <Tick          ; up and down, throwing sparks
        tax
        lda Sine,x
        bmi .up
        lda #DOWN_|I_
        bra .hold
.up:    lda #UP_|I_
.hold:  sta <Held
        lda #60
        sta <Safe
        rts

Hearts: stz <Which
.each:  lda <Which
        cmp <Lives
        bcs .done
        asl a
        asl a
        asl a
        asl a
        clc
        adc #198
        sta <SpriteX
        stz <SpriteX+1
        lda #4
        sta <SpriteY
        stz <SpriteY+1
        sprite_ HEART, 0, 3
        inc <Which
        bra .each
.done:  rts

Fly:    lda <Over
        bne .gone
        bbr4 <Held, .down
        lda <FlyY
        cmp #20
        bcc .down
        dec <FlyY
        dec <FlyY
.down:  bbr6 <Held, .left
        lda <FlyY
        cmp #190
        bcs .left
        inc <FlyY
        inc <FlyY
.left:  bbr7 <Held, .right
        lda <FlyX
        cmp #6
        bcc .right
        dec <FlyX
        dec <FlyX
.right: bbr5 <Held, .safe
        lda <FlyX
        cmp #200
        bcs .safe
        inc <FlyX
        inc <FlyX
.safe:  lda <Safe
        beq .show
        dec <Safe
        lda <Playing_
        beq .show
        bbs1 <Tick, .gone    ; it flickers while it's safe
.show:  lda <FlyX
        sta <SpriteX
        stz <SpriteX+1
        lda <FlyY
        sta <SpriteY
        stz <SpriteY+1
        bbs2 <Tick, .other
        sprite_ FLY, $01, 0
        rts
.other: sprite_ FLY+$80, $01, 0
.gone:  rts

; Sparks: another when there's one to spare, and on they go.
Throw:  lda <Cool
        beq .can
        dec <Cool
        bra .move
.can:   lda <Held
        and #I_|II_
        beq .move
        lda <Over
        bne .move
        clx
.look:  lda SparkX,x
        beq .this
        inx
        cpx #SPARKS
        bne .look
        bra .move
.this:  lda <FlyX
        clc
        adc #24
        sta SparkX,x
        lda <FlyY
        sta SparkY,x
        lda #9
        sta <Cool
        lda <Playing_
        beq .move
        noise 160, 12, 8
.move:  clx
.each:  lda SparkX,x
        beq .next
        clc
        adc #6
        bcc .there
        cla
.there: sta SparkX,x
        beq .next
        sta <SpriteX
        stz <SpriteX+1
        lda SparkY,x
        sta <SpriteY
        stz <SpriteY+1
        phx
        sprite_ SPARK, 0, 0
        plx
.next:  inx
        cpx #SPARKS
        bne .each
        rts

; Something's gone: at A and Y, for a third of a second.
Bang:   phx
        clx
.look:  sta <SpriteX
        lda BurstOn,x
        beq .this
        lda <SpriteX
        inx
        cpx #BURSTS
        bne .look
        plx
        rts
.this:  lda <SpriteX
        sta BurstX,x
        tya
        sta BurstY,x
        lda #18
        sta BurstOn,x
        plx
        rts
Bursts: clx
.each:  lda BurstOn,x
        beq .next
        dec BurstOn,x
        lda BurstX,x
        sta <SpriteX
        stz <SpriteX+1
        lda BurstY,x
        sta <SpriteY
        stz <SpriteY+1
        lda BurstOn,x
        cmp #12
        bcs .first
        cmp #6
        bcs .second
        phx
        sprite_ BURST+$200, $11, 3
        plx
        bra .next
.first: phx
        sprite_ BURST, $11, 3
        plx
        bra .next
.second: phx
        sprite_ BURST+$100, $11, 3
        plx
.next:  inx
        cpx #BURSTS
        bne .each
        rts

; Is something at SpriteX (32 along) and SpriteY, and Points each way, where a spark is? Carry's set if it is, and that's the end of the spark.
Struck: cly
.each:  lda SparkX,y
        beq .next
        clc                 ; (the middle of the spark)
        adc #40
        sta <Text
        cla
        rol a
        sta <Text+1
        sec
        lda <Text
        sbc <SpriteX
        sta <Text
        lda <Text+1
        sbc <SpriteX+1
        bne .next
        lda <Text
        cmp <Points
        bcs .next
        sec
        lda SparkY,y
        adc #7
        sbc <SpriteY
        bcc .next
        cmp <Points
        bcs .next
        cla
        sta SparkX,y
        sec
        rts
.next:  iny
        cpy #SPARKS
        bne .each
        clc
        rts

; And is the firefly?
Touched: lda <Safe
        ora <Over
        bne .no
        lda <FlyX
        clc
        adc #48
        sta <Text
        cla
        rol a
        sta <Text+1
        sec
        lda <Text
        sbc <SpriteX
        tay
        lda <Text+1
        sbc <SpriteX+1
        bne .no
        cpy <Points
        bcs .no
        lda <FlyY
        clc
        adc #8
        sec
        sbc <SpriteY
        bcc .no
        cmp <Points
        bcs .no
        noise 300, 40, 30
        lda <FlyX
        ldy <FlyY
        jsr Bang
        lda #120
        sta <Safe
        dec <Lives
        bne .no
        lda #1
        sta <Over
        jmp KeepBest
.no:    rts

; A more to the score, in tens
More:   sed
        clc
        adc <Score
        sta <Score
        lda <Score+1
        adc #0
        sta <Score+1
        lda <Score+2
        adc #0
        sta <Score+2
        cld
        rts

Moths:  lda <QueenHits      ; not while there's a queen
        bne .each_
        dec <NextMoth
        bne .each_
        lda <Level_         ; more of them as it goes on
        asl a
        asl a
        eor #$FF
        sec
        adc #56
        cmp #18
        bcs .often
        lda #18
.often: sta <NextMoth
        clx
.look:  lda MothOn,x
        beq .this
        inx
        cpx #MOTHS
        bne .look
        bra .each_
.this:  inc MothOn,x
        lda #32
        sta MothX,x
        lda #1
        sta MothXH,x
        jsr Chance
        and #127
        adc #24
        sta MothY,x
        jsr Chance
        sta MothPart,x
        and #$30
        sta MothSize,x
.each_: clx
.each:  lda MothOn,x
        bne .move
.go:    jmp .next
.move:  clc                 ; along, by one more than the level,
        lda MothX,x
        sbc <Level_
        sta MothX,x
        lda MothXH,x
        sbc #0
        bcs .along
        stz MothOn,x        ; (it's gone past)
        bra .go
.along: sta MothXH,x
        sta <SpriteX+1
        lda MothX,x
        sta <SpriteX
        inc MothPart,x      ; and up and down
        inc MothPart,x
        ldy MothPart,x
        lda Sine,y
        cmp #$80
        ror a
        cmp #$80
        ror a
        ldy MothSize,x
        bne .big
        cmp #$80
        ror a
.big:   clc
        adc MothY,x
        sta <SpriteY
        stz <SpriteY+1
        lda #28
        sta <Points
        phx
        jsr Struck
        plx
        bcc .alive
        stz MothOn,x
        lda <SpriteX+1      ; (one that's off the edge goes without a burst)
        bne .quiet
        lda <SpriteX
        sec
        sbc #32
        bcc .quiet
        ldy <SpriteY
        jsr Bang
.quiet: lda <Playing_
        beq .go
        noise 700, 60, 14
        lda #$10
        jsr More
        dec <Kills
        beq *+5
            jmp .go
        jsr QueenComes
        jmp .next
.alive: phx
        jsr Touched
        sec                 ; back to where the screen starts
        lda <SpriteX
        sbc #32
        sta <SpriteX
        lda <SpriteX+1
        sbc #0
        sta <SpriteX+1
        lda <Tick
        and #8
        beq .shut
        sprite_ MOTH, $11, 1
        bra .drawn
.shut:  sprite_ MOTH+$100, $11, 1
.drawn: plx
.next:  inx
        cpx #MOTHS
        beq .done
        jmp .each
.done:  rts

QueenComes:
        lda #32
        sta <QueenX
        lda #1
        sta <QueenX+1
        lda #12
        sta <QueenHits
        lda #16
        sta <Kills
        rts
Queen:  lda <QueenHits
        bne .on
        rts
.on:    lda <QueenHurt
        beq .well
        dec <QueenHurt
.well:  lda <QueenX+1       ; in from the right, and then to and fro
        bne .in
        lda <QueenX
        cmp #200
        bcs .in
        ldx <Tick
        lda Sine,x
        bmi .in
        inc <QueenX
        bra .up
.in:    lda <QueenX
        bne .low
        dec <QueenX+1
.low:   dec <QueenX
.up:    ldx <Tick
        lda Sine,x
        cmp #$80
        ror a
        clc
        adc #90
        sta <SpriteY
        stz <SpriteY+1
        lda <QueenX
        sta <SpriteX
        lda <QueenX+1
        sta <SpriteX+1
        lda #60
        sta <Points
        jsr Touched
        jsr Struck
        bcc .draw
        lda #6
        sta <QueenHurt
        noise 400, 30, 10
        dec <QueenHits
        bne .draw
        ; Down she goes: four bursts, and it all gets faster.
        lda <QueenX
        sec
        sbc #32
        ldy <SpriteY
        jsr .two
        lda <SpriteY
        clc
        adc #32
        tay
        lda <QueenX
        sec
        sbc #32
        jsr .two
        noise 900, 30, 40
        lda #$99
        jsr More
        lda #$51
        jsr More
        lda <Level_
        cmp #3
        beq .fast
        inc <Level_
.fast:  lda #60
        sta <NextMoth
        rts
.two:   phy
        pha
        jsr Bang
        pla
        ply
        clc
        adc #32
        jmp Bang
.draw:  lda <QueenHurt      ; she shakes when she's hit
        and #3
        sta <Text
        sec
        lda <SpriteX
        sbc #32
        sta <SpriteX
        lda <SpriteX+1
        sbc #0
        sta <SpriteX+1
        clc
        lda <SpriteX
        adc <Text
        sta <SpriteX
        bcc .wings
        inc <SpriteX+1
.wings: lda <Tick
        and #8
        beq .shut
        sprite_ QUEEN, $31, 2
        jsr .right
        sprite_ QUEEN+$200, $31, 2
        rts
.shut:  sprite_ QUEEN+$400, $31, 2
        jsr .right
        sprite_ QUEEN+$600, $31, 2
        rts
.right: clc
        lda <SpriteX
        adc #32
        sta <SpriteX
        bcc .same
        inc <SpriteX+1
.same:  rts

; Everything behind goes by: the stars a dot every four frames, and the nearest grass three every one.
Slide:  lda <Tick
        and #3
        bne .grass
        inc <Sky
        bne .grass
        inc <Sky+1
.grass: clx
        lda #1
.row:   sta <Text
        clc
        adc <Rows,x
        sta <Rows,x
        bcc .low
        inc <Rows+1,x
.low:   inx
        inx
        lda <Text
        inc a
        cpx #6
        bne .row
        rts

Blank:  vreg 7, 0           ; the score stays where it is
        vreg 8, 0
        vreg 6, 64+16
        stz <Split
        rts
; Each part of the picture's further across than the last.
Raster: ldx <Split
        st0 #7
        lda <Sky,x
        sta VDCL
        lda <Sky+1,x
        sta VDCH
        st0 #6
        lda .next,x
        sta VDCL
        lda .next+1,x
        sta VDCH
        inx
        inx
        stx <Split
        rts
.next:  .dw 64+128, 64+160, 64+192, 0

; The backup memory's a list: after sixteen bytes about itself there's each
; thing that's kept, with how long it is, a sum, and its name. (All of which is
; how System Cards have it, so that they can see to it.)
BmOpen: csl
        tma #6
        sta <Which
        lda #$F7
        tam #6
        lda #$80
        sta $1807
        lda $C000
        cmp #'H'
        bne .no
        lda $C001
        cmp #'U'
        bne .no
        lda #$10
        sta <Entry
        lda #$C0
        sta <Entry+1
.look:  lda [Entry]
        ldy #1
        ora [Entry],y
        beq .no             ; that's all there is
        ldy #15
.same:  lda [Entry],y
        cmp .name-4,y
        bne .on
        dey
        cpy #3
        bne .same
        clc
        rts
.on:    lda [Entry]
        ldy #1
        clc
        pha
        lda [Entry],y
        tay
        pla
        adc <Entry
        sta <Entry
        tya
        adc <Entry+1
        sta <Entry+1
        cmp #$C8
        bcc .look
.no:    sec
        rts
.name:  .db 0, 0, "FIREFLY   "
BmShut: lda $1803
        lda <Which
        tam #6
        csh
        rts

FindBest:
        jsr BmOpen
        bcs .out
        ldy #18
        clx
.byte:  lda [Entry],y
        sta <Best,x
        dey
        inx
        cpx #3
        bne .byte
.out:   jmp BmShut

KeepBest:
        lda <Score          ; is it better?
        cmp <Best
        lda <Score+1
        sbc <Best+1
        lda <Score+2
        sbc <Best+2
        bcs *+5
            jmp .out
        tii Score, Best, 3
        jsr BmOpen
        bcc .there
        lda $C000
        cmp #'H'
        bne .shut
        sec                 ; is there room for another? It takes nineteen, and two for the end of the list.
        lda $C004
        sbc $C006
        tax
        lda $C005
        sbc $C007
        bcc .shut
        bne .room
        cpx #21
        bcc .shut
.room:  lda #19
        sta [Entry]
        cla
        ldy #1
        sta [Entry],y
        ldy #4
.name:  lda BmOpen.name-4,y
        sta [Entry],y
        iny
        cpy #16
        bne .name
        ldy #19
        cla
        sta [Entry],y
        iny
        sta [Entry],y
        clc
        lda $C006
        adc #19
        sta $C006
        bcc .there
        inc $C007
.there: ldy #18
        clx
.byte:  lda <Best,x
        sta [Entry],y
        dey
        inx
        cpx #3
        bne .byte
        stz <Text           ; what makes it all add up to nothing
        stz <Text+1
        ldy #4
.sum:   sec
        lda <Text
        sbc [Entry],y
        sta <Text
        bcs .high
        dec <Text+1
.high:  iny
        cpy #19
        bne .sum
        ldy #2
        lda <Text
        sta [Entry],y
        iny
        lda <Text+1
        sta [Entry],y
.shut:  jsr BmShut
.out:   rts

; The tune: quick, and not too sure of itself
Song:   .db 6
        .dw Lead, Under, Low, Chord, 0, Tap
Lead:   .db 2, 24, 3, $EF
        .db A4,2, C5,1, E5,3, D5,2, C5,2, B4,2, C5,2, A4,2
        .db G4,2, B4,1, D5,3, C5,2, B4,4, 0,4
        .db A4,2, C5,1, E5,3, G5,2, F5,2, E5,2, D5,2, C5,2
        .db B4,2, Gs4,2, B4,2, D5,2, C5,2, A4,4, 0,2
        .db F5,3, E5,1, D5,2, A4,2, E5,3, D5,1, C5,2, G4,2
        .db D5,3, C5,1, B4,2, E4,2, C5,2, B4,2, A4,4
        .db $FF
Under:  .db 0, 18, 2, $4E
        .db E4,1, A4,1, C5,1, A4,1, E4,1, A4,1, C5,1, A4,1, E4,1, A4,1, C5,1, A4,1, E4,1, A4,1, C5,1, A4,1
        .db D4,1, G4,1, B4,1, G4,1, D4,1, G4,1, B4,1, G4,1, E4,1, Gs4,1, B4,1, Gs4,1, E4,1, Gs4,1, B4,1, Gs4,1
        .db $FF
Low:    .db 1, 31, 4, $FF
        .db A2,2, 0,1, A2,1, E3,2, A2,2, A2,2, 0,1, A2,1, E3,2, C3,2
        .db G2,2, 0,1, G2,1, D3,2, G2,2, E2,2, 0,1, E2,1, B2,2, Gs2,2
        .db $FF
Chord:  .db 3, 13, 4, $A5
        .db 0,2, C4,2, 0,2, C4,2, 0,2, C4,2, 0,2, C4,2, 0,2, B3,2, 0,2, B3,2, 0,2, D4,2, 0,2, D4,2
        .db $FF
Tap:    .db 4, 22, 1, $DD
        .db 6,2, 26,1, 28,1, 14,2, 26,2, 6,1, 6,1, 26,2, 14,2, 26,1, 24,1
        .db $FF

        .data
        .bank 1
        .org $4000
        .include "lib/firefly.inc"
        .bank 5
        .org $4000
        .include "lib/font.inc"
