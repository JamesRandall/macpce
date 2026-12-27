; Music for the six voices, and one noise at a time on the fifth.
;
; Song:   .db FRAMES A STEP
;         .dw a track for each of six voices, or 0
; A track: .db WAVE, LOUDNESS (to 31), FRAMES TO FADE BY ONE, LEFT AND RIGHT
;          .db NOTE, STEPS, ... then $FF to go round again. Note 0 is a rest.
; Wave 4 is noise, which only the last two voices can make.

        .zp
Tune    .ds 2
        .bss
AtLow   .ds 6               ; how far each has got
AtHigh  .ds 6
FromLow .ds 6
FromHigh .ds 6
StepsLeft    .ds 6               ; steps till its next note
Loud    .ds 6               ; how loud it starts, and is
LoudNow   .ds 6
Fade    .ds 6               ; how long till it's quieter
Fading  .ds 6
Noisy   .ds 6
TuneStep    .ds 1
Playing .ds 1
FxLow   .ds 1               ; a noise: how high, how fast that changes, and for how long
FxHigh  .ds 1
FxBy    .ds 1
FxLeft  .ds 1

        .code
MusicStart:
        stz Playing
        lda #$FF
        sta $0801
        stz $0809
        clx
.voice: stx $0800
        stz $0804
        stz $0807
        txa
        asl a
        tay
        lda Song+1,y
        sta <Tune
        lda Song+2,y
        sta <Tune+1
        sta AtHigh,x
        beq .none
        ldy #1
        lda [Tune],y
        sta Loud,x
        iny
        lda [Tune],y
        sta Fade,x
        iny
        lda [Tune],y
        sta $0805
        lda [Tune]
        cmp #4
        stz Noisy,x
        bne .wave
        inc Noisy,x
        bra .track
.wave:  jsr GiveWave
.track: lda #1
        sta StepsLeft,x
        clc
        lda <Tune
        adc #4
        sta AtLow,x
        sta FromLow,x
        lda <Tune+1
        adc #0
        sta AtHigh,x
        sta FromHigh,x
.none:  stz LoudNow,x
        inx
        cpx #6
        bne .voice
        ; The fifth is for noises, if there's no tune for it.
        lda AtHigh+4
        bne .go
        lda #4
        sta $0800
        lda #$FF
        sta $0805
        lda #2
        jsr GiveWave
.go:    lda #1
        sta TuneStep
        sta Playing
        rts

; Gives this voice wave A.
GiveWave:   asl a
        asl a
        asl a
        asl a
        asl a
        tay
        lda #$40            ; from its beginning
        sta $0804
        stz $0804
        phx
        ldx #32
.more:  lda Waves,y
        sta $0806
        iny
        dex
        bne .more
        plx
        rts
Waves:  .sine 32, 15, 16                                ; 0: round
        .tabb 32, (i < 16) * i * 2 + (i > 15) * (62 - i * 2) ; 1: a triangle
        .tabb 32, (i < 8) * 31                          ; 2: thin
        .tabb 32, 31 - i                                ; 3: bright

; Once a frame.
Music:  lda Playing
        bne .on
        rts
.on:    jsr MakeNoise
        dec TuneStep
        bne .fade
        lda Song
        sta TuneStep
        clx
.voice: lda AtHigh,x
        beq .next
        dec StepsLeft,x
        bne .next
        sta <Tune+1
        lda AtLow,x
        sta <Tune
.read:  lda [Tune]
        cmp #$FF
        bne .note
        lda FromLow,x
        sta <Tune
        lda FromHigh,x
        sta <Tune+1
        bra .read
.note:  stx $0800
        cmp #0
        beq .rest
        ldy Noisy,x
        bne .noise
        sec
        sbc #24
        asl a
        tay
        lda Notes,y
        sta $0802
        lda Notes+1,y
        sta $0803
        bra .loud
.noise: ora #$80
        sta $0807
.loud:  lda Loud,x
        bra .set
.rest:  cla
.set:   sta LoudNow,x
        lda Fade,x
        sta Fading,x
        ldy #1
        lda [Tune],y
        sta StepsLeft,x
        clc
        lda <Tune
        adc #2
        sta AtLow,x
        lda <Tune+1
        adc #0
        sta AtHigh,x
.next:  inx
        cpx #6
        bne .voice
.fade:  clx
.each:  lda AtHigh,x
        beq .on2
        stx $0800
        lda LoudNow,x
        beq .quiet
        dec Fading,x
        bne .same
        lda Fade,x
        sta Fading,x
        dec LoudNow,x
.same:  lda LoudNow,x
        ora #$80
.quiet: sta $0804
.on2:   inx
        cpx #6
        bne .each
        rts

; Makes a noise: from A and X (how low), changing by Y, for as many frames as there are in FxLeft.
MakeNoise:  lda FxLeft
        beq .out
        ldx #4
        stx $0800
        dec FxLeft
        beq .end
        lda FxLow
        sta $0802
        lda FxHigh
        sta $0803
        lda FxLeft
        cmp #15
        bcc .level
        lda #15
.level: asl a
        ora #$81
        sta $0804
        cly
        lda FxBy
        bpl .up
        dey
.up:    clc
        adc FxLow
        sta FxLow
        tya
        adc FxHigh
        and #$0F
        sta FxHigh
.out:   rts
.end:   stz $0804
        rts
; noise HOW LOW, BY HOW MUCH IT CHANGES, FRAMES
noise   .macro
        stz FxLeft
        lda #LOW(\1)
        sta FxLow
        lda #HIGH(\1)
        sta FxHigh
        lda #\2
        sta FxBy
        lda #\3
        sta FxLeft
        .endm

Notes:  .notes 24, 84

C1  = 24
Cs1 = 25
D1  = 26
Ds1 = 27
E1  = 28
F1  = 29
Fs1 = 30
G1  = 31
Gs1 = 32
A1  = 33
As1 = 34
B1  = 35
C2  = 36
Cs2 = 37
D2  = 38
Ds2 = 39
E2  = 40
F2  = 41
Fs2 = 42
G2  = 43
Gs2 = 44
A2  = 45
As2 = 46
B2  = 47
C3  = 48
Cs3 = 49
D3  = 50
Ds3 = 51
E3  = 52
F3  = 53
Fs3 = 54
G3  = 55
Gs3 = 56
A3  = 57
As3 = 58
B3  = 59
C4  = 60
Cs4 = 61
D4  = 62
Ds4 = 63
E4  = 64
F4  = 65
Fs4 = 66
G4  = 67
Gs4 = 68
A4  = 69
As4 = 70
B4  = 71
C5  = 72
Cs5 = 73
D5  = 74
Ds5 = 75
E5  = 76
F5  = 77
Fs5 = 78
G5  = 79
Gs5 = 80
A5  = 81
As5 = 82
B5  = 83
C6  = 84
Cs6 = 85
D6  = 86
Ds6 = 87
E6  = 88
F6  = 89
Fs6 = 90
G6  = 91
Gs6 = 92
A6  = 93
As6 = 94
B6  = 95
C7  = 96
Cs7 = 97
D7  = 98
Ds7 = 99
E7  = 100
F7  = 101
Fs7 = 102
G7  = 103
Gs7 = 104
A7  = 105
As7 = 106
B7  = 107
