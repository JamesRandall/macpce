; MacPCE's own System Card: what a disc needs to start, and to go on.
;
; It's written from what's publicly known of how a disc calls a System Card
; (where each call is, and what goes in and comes out), and has none of the
; original in it. So there's no Japanese lettering, and its music player and
; its drawing calls do nothing: a disc that needs those needs a real one.

irq2_hook   = $F8:2200
irq1_hook   = $F8:2202
timer_hook  = $F8:2204
nmi_hook    = $F8:2206
vsync_hook  = $F8:2208
hsync_hook  = $F8:220A
bg_x1       = $F8:220C
bg_x2       = $F8:220E
bg_y1       = $F8:2210
bg_y2       = $F8:2212
satb_addr   = $F8:2214
sprptr      = $F8:2216
spryl       = $F8:2217
color_cmd   = $F8:221F
bgc_ptr     = $F8:2220
bgc_len     = $F8:2222
sprc_ptr    = $F8:2223
sprc_len    = $F8:2225
joyena      = $F8:2227
joynow      = $F8:2228
joytrg      = $F8:222D
joyold      = $F8:2232
irq_cnt     = $F8:2241
vdc_mwr     = $F8:2242
vdc_dcr     = $F8:2243
vce_cr      = $F8:2244
vdc_hdw     = $F8:2245
vdc_vdw     = $F8:2246
rndseed     = $F8:2249
command     = $F8:224C
reply       = $F8:2256
kept        = $F8:2260
tnomin      = $F8:226A
tnomax      = $F8:226B
outmin      = $F8:226C
base0       = $F8:2274
base1       = $F8:2277
status      = $F8:227B
reset_hook  = $F8:2284
upload      = $F8:2286
map_it      = $F8:228E
cplay_left  = $F8:229E
cplay_at    = $F8:22A1
streaming   = $F8:22A4
ad_mode     = $F8:22A5
ad_size     = $F8:22A6
ad_addr     = $F8:22A8
ad_rate     = $F8:22AA
cd_busy     = $F8:22B0
chunk       = $F8:22B1
left        = $F8:22B2
want        = $F8:22B4
sectors     = $F8:22B6
was_there   = $F8:22B7
track       = $F8:22B8
spare       = $F8:22B9
flags       = $F8:22BB
sum         = $F8:22BC
size        = $F8:22BE
bank_now    = $F8:22C0
old_base    = $F8:22C1
old_command = $F8:22C4

ptr         = $F8:20DC
src         = $F8:20DE
n           = $F8:20E0
cnt         = $F8:20E2
tmp         = $F8:20E3
main_sw     = $F8:20E7
_si         = $F8:20EE
_di         = $F8:20F0
vdc_crl     = $F8:20F3
vdc_crh     = $F8:20F4
irq_vec     = $F8:20F5
vdc_sr      = $F8:20F6
vdc_reg     = $F8:20F7
_ax         = $F8:20F8
_al         = $F8:20F8
_ah         = $F8:20F9
_bx         = $F8:20FA
_bl         = $F8:20FA
_bh         = $F8:20FB
_cx         = $F8:20FC
_cl         = $F8:20FC
_ch         = $F8:20FD
_dx         = $F8:20FE
_dl         = $F8:20FE
_dh         = $F8:20FF

VDC_AR      = $FF:0000
VDC_DL      = $FF:0002
VDC_DH      = $FF:0003
CD_BUS      = $FF:1800
CD_PORT     = $FF:1801
CD_ACK      = $FF:1802
CD_FLAGS    = $FF:1803
CD_DATA     = $FF:1808
AD_LOW      = $FF:1808
AD_HIGH     = $FF:1809
AD_DATA     = $FF:180A
AD_DMA      = $FF:180B
AD_FLAGS    = $FF:180C
AD_CONTROL  = $FF:180D
AD_SPEED    = $FF:180E
CD_FADER    = $FF:180F

; Selects one of the video chip's registers, and says so for the interrupts.
select      .macro
            lda #\1
            sta <vdc_reg
            sta VDC_AR
            .endm

            .bank 0
            .org $E000

            jmp cd_boot
            jmp cd_reset
            jmp cd_base
            jmp cd_read
            jmp cd_seek
            jmp cd_exec
            jmp cd_play
            jmp cd_search
            jmp cd_pause
            jmp cd_stat
            jmp cd_subq
            jmp cd_dinfo
            jmp cd_contnts
            jmp cd_subrd
            jmp cd_pcmrd
            jmp cd_fade
            jmp ad_reset
            jmp ad_trans
            jmp ad_read
            jmp ad_write
            jmp ad_play
            jmp ad_cplay
            jmp ad_stop
            jmp ad_stat
            jmp bm_format
            jmp bm_free
            jmp bm_read
            jmp bm_write
            jmp bm_delete
            jmp bm_files
            jmp ex_getver
            jmp ex_setvec
            jmp ex_getfnt
            jmp ex_joysns
            jmp nothing         ; ex_joyrep
            jmp ex_scrsiz
            jmp ex_dotmod
            jmp ex_scrmod
            jmp ex_imode
            jmp nothing         ; ex_vmode
            jmp nothing         ; ex_hmode
            jmp ex_vsync
            jmp ex_rcron
            jmp ex_rcroff
            jmp ex_irqon
            jmp ex_irqoff
            jmp ex_bgon
            jmp ex_bgoff
            jmp ex_spron
            jmp ex_sproff
            jmp ex_dspon
            jmp ex_dspoff
            jmp ex_dmamod
            jmp ex_sprdma
            jmp ex_satclr
            jmp ex_sprput
            jmp ex_setrcr
            jmp ex_setred
            jmp ex_setwrt
            jmp nothing         ; ex_setdma
            jmp ex_binbcd
            jmp ex_bcdbin
            jmp ex_rnd
            jmp ma_mul8u
            jmp ma_mul8s
            jmp ma_mul16u
            jmp ma_div16s
            jmp ma_div16u
            jmp nothing         ; ma_sqrt
            jmp nothing         ; ma_sin
            jmp nothing         ; ma_cos
            jmp nothing         ; ma_atni
            jmp quiet           ; psg_bios
            jmp nothing         ; grp_bios
            jmp ex_memopen
            jmp nothing         ; psg_driver
            jmp ex_colorcmd
            jmp nothing
            jmp nothing
            jmp ma_mul16s
            jmp ma_cbasis

nothing:    cla
            rts

; Starting

cd_boot:
Start:      sei
            csh
            cld
            ldx #$FF
            txs
            txa
            tam #0
            lda #$F8
            tam #1
            lda #$80
            tam #2
            inc a
            tam #3
            inc a
            tam #4
            inc a
            tam #5
            lda #$87
            tam #6
            stz $2000
            tii $2000, $2001, $1FFF
            lda VDC_AR
            lda #7
            sta $1402
            stz $1403
            stz $0C01

            lda #$1F
            sta joyena
            lda #LOW(cd_boot)
            sta reset_hook
            lda #HIGH(cd_boot)
            sta reset_hook+1
            tii hooks, irq2_hook, 12
            jsr quiet
            jsr ad_reset

            stz <vdc_crh
            jsr ex_irqon
            cla
            ldx #32
            ldy #28
            jsr ex_scrmod
            lda #1
            jsr ex_scrsiz
            lda #$10
            jsr ex_dmamod
            stz satb_addr
            lda #$7F
            sta satb_addr+1
            jsr screen
            lda #5
            sta $1402           ; the video chip's interrupts, but not the CD's
            cli
            jsr ex_dspon
            jsr ex_vsync

            jsr cd_reset
            jsr cd_contnts
            cmp #0
            bne .none
            jsr find_data
            bcs .sound
            jsr load
            lda #6
            jsr say
            bra .stop
.sound:     lda #4
            jsr say
            bra .stop
.none:      lda #2
            jsr say
.stop:      jsr ex_vsync
            bra .stop

; The first two sectors have the disc's own way of starting itself.
load:       stz <_cl
            stz <_ch
            stz <_dl
            stz <_bl
            lda #$28
            sta <_bh
            lda #1
            sta <_dh
            inc a
            sta <_al
            jsr cd_read
            cmp #0
            bne .no
            clx
.same:      lda $3020,x
            cmp words,x
            bne .no
            inx
            cpx #22
            bne .same
            ; It checks its own words against the card's, there: so there they are.
            tii $3020, $DFB6, $4A
            jmp $2B26
.no:        rts
words:      .db "PC Engine CD-ROM SYSTEM"

; What's on the screen when there's nothing to start.
screen:     stz <_al
            cla
            clx
            jsr ex_setwrt
            ldx #$80
            cly
.clear:     st1 #$20
            st2 #$02
            dey
            bne .clear
            dex
            bne .clear

            ; The letters, at tile $200 and on: every plane the same, so they're colour 15.
            cla
            ldx #$22
            jsr ex_setwrt
            lda #LOW(font)
            sta <ptr
            lda #HIGH(font)&$1F|$C0
            sta <ptr+1
            tma #6
            pha
            lda #BANK(font)
            tam #6
            ldx #64
            jsr letters
            ; (And the small ones, which look like the big ones.)
            lda #LOW(font)
            sta <ptr
            lda #HIGH(font)&$1F|$C0
            sta <ptr+1
            ldx #32
            jsr letters
            pla
            tam #6

            ; A band, two lines deep.
            cla
            ldx #$2F
            jsr ex_setwrt
            ldx #16
.solid:     st1 #$FF
            st2 #$FF
            dex
            bne .solid
            lda #$C0
            ldx #$01
            jsr ex_setwrt
            ldx #64
.band:      st1 #$F0
            st2 #$12
            dex
            bne .band

            tia colours, $0404, 32
            lda #$1F
            sta $0402
            stz $0403
            lda #$B9
            sta $0404
            lda #0
            sta $0405
            cla
            jmp say

letters:    cly
.letter:    lda [ptr],y
            sta VDC_DL
            sta VDC_DH
            iny
            iny
            cpy #16
            bne .letter
            cly
.again:     lda [ptr],y
            sta VDC_DL
            sta VDC_DH
            iny
            iny
            cpy #16
            bne .again
            lda <ptr
            clc
            adc #32
            sta <ptr
            bcc .same
            inc <ptr+1
.same:      cly
            dex
            bne .letter
            rts

colours:    .rgb $F4F0E8, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, $483830

; Message A, in the middle.
say:        tax
            lda messages,x
            sta <ptr
            lda messages+1,x
            sta <ptr+1
            cly
.line:      lda [ptr],y
            beq .done
            pha
            iny
            lda [ptr],y
            iny
            tax
            pla
            phy
            sax
            jsr ex_setwrt
            ply
.letter:    lda [ptr],y
            iny
            cmp #0
            beq .line
            sta VDC_DL
            st2 #$02
            bra .letter
.done:      rts
messages:   .dw .title, .none, .sound, .bad
.title:     .db HIGH(9*64+8), LOW(9*64+8), "THE SYSTEM CARD", 0
            .db HIGH(11*64+10), LOW(11*64+10), "THAT'S FREE", 0, 0
.none:      .db HIGH(16*64+5), LOW(16*64+5), "THERE'S NO DISC IN IT", 0, 0
.sound:     .db HIGH(16*64+7), LOW(16*64+7), "THERE'S ONLY MUSIC", 0
            .db HIGH(18*64+10), LOW(18*64+10), "ON THIS DISC", 0, 0
.bad:       .db HIGH(16*64+7), LOW(16*64+7), "THIS DISC DOESN'T", 0
            .db HIGH(18*64+8), LOW(18*64+8), "START BY ITSELF", 0, 0

hooks:      .dw return, return, return, return, back, back
return:     rti
back:       rts

; Interrupts

Irq1:       bbr1 <irq_vec, .ours
            jmp [irq1_hook]
.ours:      pha
            phx
            phy
            lda VDC_AR
            sta <vdc_sr
            bbr5 <vdc_sr, .line
            st0 #5
            lda <vdc_crl
            sta VDC_DL
            lda <vdc_crh
            sta VDC_DH
            inc irq_cnt
            bbs5 <irq_vec, .hook
            st0 #7
            tii bg_x1, VDC_DL, 2
            st0 #8
            tii bg_y1, VDC_DL, 2
            jsr ex_colorcmd
            inc rndseed
            jsr stream
            jsr ex_joysns
.hook:      bbr4 <irq_vec, .line
            bsr .vsync
.line:      bbr2 <vdc_sr, .end
            bbs7 <irq_vec, .hook2
            bsr back
            bsr back
            st0 #7
            tii bg_x2, VDC_DL, 2
            st0 #8
            tii bg_y2, VDC_DL, 2
.hook2:     bbr6 <irq_vec, .end
            bsr .hsync
.end:       lda <vdc_reg
            sta VDC_AR
            ply
            plx
            pla
            rti
.vsync:     jmp [vsync_hook]
.hsync:     jmp [hsync_hook]

Irq2:       bbr0 <irq_vec, .ours
            jmp [irq2_hook]
.ours:      pha
            lda CD_ACK          ; nobody wants it, and it'd never stop asking
            and #$80
            sta CD_ACK
            pla
            rti
Timer:      bbr2 <irq_vec, .ours
            jmp [timer_hook]
.ours:      stz $1403
            rti
Nmi:        bbr3 <irq_vec, .ours
            jmp [nmi_hook]
.ours:      rti

; The drive

; Sends the command, which is A long.
send:       sta <cnt
            lda #1
            sta cd_busy
.streaming: lda streaming       ; (it might be in the middle of getting some speech)
            cmp #1
            bne .free
            jsr stream_done
            bra .streaming
.free:      lda #$81
            sta CD_PORT
            sta CD_BUS
.wait:      lda CD_BUS
            and #$F8
            cmp #$D0
            bne .wait
            clx
.next:      tst #$40, CD_BUS
            beq .next
            lda command,x
            sta CD_PORT
            jsr acknowledge
            inx
            cpx <cnt
            bne .next
            rts
acknowledge:
            lda CD_ACK
            ora #$80
            sta CD_ACK
.low:       tst #$40, CD_BUS
            bne .low
            and #$7F
            sta CD_ACK
            rts

; How it went: A is 0 if it did. Anything that's still to be read is thrown away.
result:     lda CD_BUS
            and #$F8
            cmp #$C8
            bne .status
            lda CD_DATA
            bra result
.status:    cmp #$D8
            bne result
            lda CD_PORT
            sta status
            jsr acknowledge
.message:   lda CD_BUS
            and #$F8
            cmp #$F8
            bne .message
            lda CD_PORT
            jsr acknowledge
.free:      tst #$80, CD_BUS
            bne .free
            stz cd_busy
            lda status
            beq .good
            lda #1
.good:      cmp #0
            rts

clear_command:
            stz command
            tii command, command+1, 9
            rts

; Up to ten bytes of an answer, and how it went.
answer:     clx
.wait:      lda CD_BUS
            and #$F8
            cmp #$D8
            beq result
            cmp #$C8
            bne .wait
            lda CD_DATA
            cpx #10
            bcs .wait
            sta reply,x
            inx
            bra .wait

cd_reset:   lda #2
            sta $1804
            lda #20
            jsr rest
            stz $1804
            stz CD_ACK
            stz streaming
            stz cd_busy
            lda #20
rest:       clx
.wait:      nop
            nop
            dex
            bne .wait
            dec a
            bne .wait
            cla
            rts

cd_stat:    cmp #0
            bne .ready
            lda CD_BUS
            and #$80
            rts
.ready:     jsr clear_command
            lda #6
            jsr send
            jmp result

; Where the disc's first and last tracks are, and where it ends.
cd_contnts: jsr info0
            bne .out
            tii reply, tnomin, 2
            jsr clear_command
            lda #1
            jsr info
            bne .out
            tii reply, outmin, 3
            cla
.out:       rts
info0:      jsr clear_command
            cla
info:       sta command+1
            lda #$DE
            sta command
            lda #10
            jsr send
            jmp answer

; The first track with a program on. Carry's set if there isn't one.
find_data:  lda tnomin
.next:      sta track
            jsr where
            bne .no
            lda reply+3
            and #4
            bne .here
            lda track
            cmp tnomax
            beq .no
            sed
            clc
            adc #1
            cld
            bra .next
.no:        sec
            rts
.here:      jsr to_sector
            tii n, base0, 1
            lda <n+1
            sta base0+1
            lda <n
            sta base0+2
            lda <tmp
            sta base0
            clc
            rts

; Where track A starts: in reply, as minutes, seconds and frames.
where:      pha
            jsr clear_command
            pla
            sta command+2
            lda #2
            jmp info

; The minutes, seconds and frames in reply as a sector: tmp, n+1 and n, the biggest first.
to_sector:  lda reply
            jsr ex_bcdbin
            sta <n
            stz <n+1
            lda #60
            jsr times
            lda reply+1
            jsr ex_bcdbin
            clc
            adc <n
            sta <n
            bcc .on
            inc <n+1
.on:        lda <n              ; two seconds don't count
            sec
            sbc #2
            sta <n
            bcs .over
            dec <n+1
.over:      lda #75
            jsr times
            lda reply+2
            jsr ex_bcdbin
            clc
            adc <n
            sta <n
            bcc .out
            inc <n+1
            bne .out
            inc <tmp
.out:       rts
; n times A, into tmp, n+1 and n.
times:      sta <cnt
            lda <n
            sta <src
            lda <n+1
            sta <src+1
            stz <n
            stz <n+1
            stz <tmp
            ldx #8
.bit:       asl <n
            rol <n+1
            rol <tmp
            asl <cnt
            bcc .no
            clc
            lda <src
            adc <n
            sta <n
            lda <src+1
            adc <n+1
            sta <n+1
            bcc .no
            inc <tmp
.no:        dex
            bne .bit
            rts

; Says where the program's track is: _bh is how it's said.
cd_base:    lda <_bh
            and #$C0
            beq .sector
            cmp #$40
            beq .time
            lda <_al
            jsr where
            bne .out
            bra .found
.time:      tii _ax, reply, 3
.found:     jsr to_sector
            bra .keep
.sector:    lda <_al
            sta <tmp
            lda <_ah
            sta <n+1
            lda <_bl
            sta <n
.keep:      bbs0 <_ch, .second
            lda <tmp
            sta base0
            lda <n+1
            sta base0+1
            lda <n
            sta base0+2
.second:    bbs1 <_ch, .done
            lda <tmp
            sta base1
            lda <n+1
            sta base1+1
            lda <n
            sta base1+2
.done:      cla
.out:       rts

; Starts reading from _cl, _ch, _dl: `sectors` of them.
start_read: jsr clear_command
            lda #8
            sta command
            clc
            lda <_dl
            adc base0+2
            sta command+3
            lda <_ch
            adc base0+1
            sta command+2
            lda <_cl
            adc base0
            and #$1F
            sta command+1
            lda sectors
            sta command+4
            lda #6
            jmp send

; How many sectors _ax bytes are.
round_up:   clc
            lda <_ax
            adc #$FF
            lda <_ax+1
            adc #7
            ror a
            lsr a
            lsr a
            sta sectors
            rts

cd_read:    tii _ax, kept, 8
            jsr reading
            beq .good
            ; There may be another copy, somewhere else on the disc.
            tay
            lda base1
            ora base1+1
            ora base1+2
            beq .bad
            tii kept, _ax, 8
            tii base0, old_base, 3
            tii base1, base0, 3
            jsr reading
            tii old_base, base0, 3
            tay
.bad:       tya
.good:      pha
            tii kept, _ax, 8
            pla
            cmp #0
            rts

reading:    stz flags           ; bit 7: just some bytes; 6: it's for video memory; 5: into banks
            lda <_dh
            beq .bytes
            cmp #$FE
            beq .video_bytes
            cmp #$FF
            beq .video
            cmp #2
            bcc .sectors
            cmp #7
            bcs .sectors
            ; Into banks, by way of one of the eight pages.
            jsr mapper
            lda #$20
            sta flags
            lda <_bl
            sta bank_now
            lda <_dh
            asl a
            asl a
            asl a
            asl a
            asl a
            sta <_bh
            stz <_bl
.sectors:   lda <_al
            sta sectors
            bra .go
.video_bytes:
            lda #$40
            sta flags
.bytes:     smb7 <_dh
            lda flags
            ora #$80
            sta flags
            lda <_ax
            sta left
            lda <_ax+1
            sta left+1
            jsr round_up
            bra .where
.video:     lda #$40
            sta flags
            lda <_al
            sta sectors
.where:     lda flags
            and #$40
            beq .go
            lda <_bl
            ldx <_bh
            jsr ex_setwrt
.go:        lda sectors
            bne .some
            rts
.some:
            tst #$20, flags
            beq .ready
            jsr page_in
.ready:     jsr start_read

.sector:    lda CD_BUS
            and #$F8
            cmp #$D8
            bne *+5
            jmp .finished
            cmp #$C8
            bne .sector
            ; This much of it's wanted.
            stz want
            lda #8
            sta want+1
            tst #$80, flags
            beq .copy
            lda left+1
            cmp #8
            bcs .whole
            sta want+1
            lda left
            sta want
            stz left
            stz left+1
            bra .copy
.whole:     sbc #8
            sta left+1
.copy:      tst #$40, flags
            bne .to_video
            lda <_bx
            sta <ptr
            lda <_bx+1
            sta <ptr+1
            cly
            ldx want+1
            beq .rest
.page:      lda CD_DATA
            sta [ptr],y
            iny
            bne .page
            inc <ptr+1
            dex
            bne .page
.rest:      cpy want
            beq .copied
            lda CD_DATA
            sta [ptr],y
            iny
            bra .rest
.copied:    lda <_bx+1
            clc
            adc #8
            sta <_bx+1
            tst #$20, flags
            beq .counted
            and #$1F
            bne .counted
            lda <_bx+1
            sec
            sbc #$20
            sta <_bx+1
            inc bank_now
            jsr page_in
            bra .counted

.to_video:  ldx want+1
            beq .few
.words:     cly
.word:      lda CD_DATA
            sta VDC_DL
            nop
            lda CD_DATA
            sta VDC_DH
            iny
            iny
            bne .word
            dex
            bne .words
.few:       cly
.pair:      cpy want
            bcs .counted
            lda CD_DATA
            sta VDC_DL
            nop
            lda CD_DATA
            sta VDC_DH
            iny
            iny
            bne .pair

.counted:   dec sectors
            beq .finished
            jmp .sector
.finished:  jsr result
            pha
            tst #$20, flags
            beq .out
            lda was_there
            jsr map_it
.out:       pla
            cmp #0
            rts

page_in:    lda bank_now
            jmp map_it

; Makes a way of changing page _dh, and remembers what's there.
mapper:     ldx <_dh
            lda bits,x
            sta map_it+1
            lda #$43            ; tma
            sta map_it
            lda #$60
            sta map_it+2
            jsr map_it
            sta was_there
            lda #$53            ; tam
            sta map_it
            rts
bits:       .db 1, 2, 4, 8, 16, 32, 64, 128

cd_exec:    lda #1
            sta <_dh
            jsr cd_read
            cmp #0
            bne .bad
            ldx #$FF
            txs
            jmp [_bx]
.bad:       rts

cd_seek:
cd_search:  jsr clear_command
            lda #$D8
            sta command
            clc
            lda <_dl
            adc base0+2
            sta command+5
            lda <_ch
            adc base0+1
            sta command+4
            lda <_cl
            adc base0
            sta command+3
            lda #10
            jsr send
            jmp result

; From _al, _ah, _bl (said the way _bh says) to _cl, _ch, _dl (the way _dh does, which also has what to do then).
cd_play:    lda <_bh
            and #$C0
            cmp #$C0            ; from where it is
            beq .to
            jsr clear_command
            lda <_bh
            and #$C0
            sta command+9
            bne .start
            lda <_al            ; (as a sector, it goes one along)
            sta command+3
            lda <_ah
            sta command+4
            lda <_bl
            sta command+5
            bra .go
.start:     tii _ax, command+2, 3
.go:        lda #$D8
            sta command
            lda #10
            jsr send
            jsr result
            bne .out
.to:        jsr clear_command
            lda <_dh
            and #$C0
            sta command+9
            bne .end
            lda <_cl
            sta command+3
            lda <_ch
            sta command+4
            lda <_dl
            sta command+5
            bra .go2
.end:       tii _cx, command+2, 3
.go2:       lda #$D9
            sta command
            lda <_dh
            and #$3F
            bne .then
            lda #3
.then:      cmp #2              ; to go on by itself, and stop when it's there
            bne .mode
            inc a
.mode:      sta command+1
            pha
            lda #10
            jsr send
            pla
            cmp #1              ; (it never says it's done, when it's to go round again)
            beq .round
            jmp result
.round:     stz cd_busy
            cla
.out:       rts

cd_pause:   jsr clear_command
            lda #$DA
            sta command
            lda #10
            jsr send
            jmp result

cd_subq:    jsr clear_command
            lda #$DD
            sta command
            lda #10
            jsr send
            jsr answer
            bne back2
            ldy #9
            bra give

; _al what, and _ah which track, into _bx.
cd_dinfo:   jsr clear_command
            lda <_ah
            sta command+2
            lda <_al
            jsr info
            bne back2
            ldy #3
give:       lda reply,y
            sta [_bx],y
            dey
            bpl give
            cla
back2:      rts

cd_subrd:   lda $1807
            sta $227E
            tst #$10, CD_FLAGS
            clc
            beq .out
            sec
.out:       rts
cd_pcmrd:   sta $1805
            ldx $1805
            ldy $1806
            lda CD_FLAGS
            and #2
            rts
cd_fade:    sta CD_FADER
            rts

; Speech

ad_reset:   lda #$80
            sta AD_CONTROL
            stz AD_CONTROL
            stz AD_DMA
            stz streaming
            stz ad_mode
            stz CD_FADER
            cla
            rts

; Where to write, or read: _bx or _cx.
write_from: ldx #3
            bra from
read_from:  ldx #$0C
from:       lda <_cx
            sta AD_LOW
            lda <_cx+1
            sta AD_HIGH
            stx AD_CONTROL
            stz AD_CONTROL
            rts

; Straight from the disc into the speech chip's memory.
ad_trans:   tst #8, AD_FLAGS
            beq .free
            lda #4
            rts
.free:      tii _ax, kept, 8
            lda <_dh
            bne .on
            tii _bx, _cx, 2
            jsr write_from
.on:        tii kept, _ax, 8
            lda <_al
            sta sectors
            beq .none
            jsr start_read
            lda #2
            sta AD_DMA
.wait:      lda CD_BUS
            and #$F8
            cmp #$D8
            bne .wait
            stz AD_DMA
            jmp result
.none:      cla
            rts

ad_read:    jsr read_from
            lda AD_DATA         ; (the first's only what was there before)
            jsr ad_place
            bcs .video
.byte:      jsr ad_count
            beq .done
.wait:      tst #$80, AD_FLAGS
            bne .wait
            lda AD_DATA
            sta [ptr]
            jsr ad_next
            bra .byte
.video:     cly
.word:      jsr ad_count
            beq .done
.busy:      tst #$80, AD_FLAGS
            bne .busy
            lda AD_DATA
            sta VDC_DL,y
            tya
            eor #1
            tay
            bra .word
.done:      jmp ad_over

ad_write:   jsr write_from
            jsr ad_place
            bcs .video
.byte:      jsr ad_count
            beq .done
            lda [ptr]
            jsr ad_put
            jsr ad_next
            bra .byte
.video:     cly
.word:      jsr ad_count
            beq .done
            lda VDC_DL,y
            jsr ad_put
            tya
            eor #1
            tay
            bra .word
.done:      jmp ad_over
ad_put:     tst #4, AD_FLAGS
            bne ad_put
            sta AD_DATA
            rts

; Where the other end of it is: carry's set if it's video memory.
ad_place:   stz flags
            lda <_ax
            sta left
            lda <_ax+1
            sta left+1
            lda <_bx
            sta <ptr
            ldx <_bx+1
            stx <ptr+1
            ldy <_dh
            cpy #$FF
            beq .video
            cpy #2
            bcc .out
            cpy #7
            bcs .near
            jsr mapper
            lda #$20
            sta flags
            lda <_bl
            sta bank_now
            jsr map_it
            lda <_dh
            asl a
            asl a
            asl a
            asl a
            asl a
            sta <ptr+1
            stz <ptr
.near:      clc
.out:       rts
.video:     phx
            pha
            jsr ex_setred
            pla
            plx
            jsr ex_setwrt
            lda #2
            sta <vdc_reg
            sta VDC_AR
            sec
            rts
ad_count:   lda left
            bne .low
            lda left+1
            beq .out
            dec left+1
.low:       dec left
            lda #1
.out:       rts
ad_next:    inc <ptr
            bne .out
            inc <ptr+1
            tst #$20, flags
            beq .out
            lda <ptr+1
            and #$1F
            bne .out
            lda <ptr+1
            sec
            sbc #$20
            sta <ptr+1
            inc bank_now
            jmp page_in
.out:       rts
ad_over:    tst #$20, flags
            beq .out
            lda was_there
            jsr map_it
.out:       cla
            rts

ad_play:    tst #8, AD_FLAGS
            beq .free
            lda #1
            rts
.free:      bbs0 <_dl, .same
            tii _bx, ad_addr, 2
            tii _ax, ad_size, 2
            lda <_dh
            sta ad_rate
.same:      lda <_dl
            sta ad_mode
ad_again:   lda ad_addr
            sta AD_LOW
            lda ad_addr+1
            sta AD_HIGH
            lda #$0C
            sta AD_CONTROL
            stz AD_CONTROL
            lda ad_size
            sta AD_LOW
            lda ad_size+1
            sta AD_HIGH
            lda #$10
            sta AD_CONTROL
            stz AD_CONTROL
            lda ad_rate
            and #15
            sta AD_SPEED
            lda #$60
            sta AD_CONTROL
            cla
            rts

ad_stop:    stz AD_CONTROL
            stz ad_mode
            stz streaming
            stz AD_DMA
            cla
            rts

ad_stat:    ldx #1
            lda AD_FLAGS
            and #8
            beq .out
            clx
            tst #4, CD_FLAGS
            beq .out
            ldx #4
.out:       cmp #0
            rts

; Plays from the disc, however long it is: _cl, _ch, _dl where, _al, _ah, _bl how many sectors, and _dh how fast.
ad_cplay:   tst #8, AD_FLAGS
            beq .free
            lda #1
            rts
.free:      jsr ad_reset
            tii _ax, cplay_left, 2
            clc
            lda <_dl
            adc base0+2
            sta cplay_at+2
            lda <_ch
            adc base0+1
            sta cplay_at+1
            lda <_cl
            adc base0
            sta cplay_at
            jsr stream_more
.first:     lda streaming
            cmp #1
            bne .play
            jsr stream_done
            bra .first
.play:      lda <_dh
            and #15
            sta AD_SPEED
            lda #$60
            sta AD_CONTROL
            cla
            rts

; Sixty times a second: speech that's to go round again, and speech that's coming from the disc.
stream:     lda ad_mode
            bpl .disc
            tst #8, AD_FLAGS
            bne .disc
            jsr ad_again
.disc:      lda cd_busy
            bne .out
            lda streaming
            beq .out
            cmp #1
            bne *+5
            jmp stream_done
            tst #4, CD_FLAGS
            bne stream_more
.out:       rts
stream_more:
            lda cplay_left+1
            bne .lots
            lda cplay_left
            beq .none
            cmp #15
            bcc .some
.lots:      lda #15
.some:      sta chunk
            tii command, old_command, 10
            jsr clear_command
            lda #8
            sta command
            lda cplay_at
            and #$1F
            sta command+1
            lda cplay_at+1
            sta command+2
            lda cplay_at+2
            sta command+3
            lda chunk
            sta command+4
            lda <cnt
            pha
            lda #6
            jsr send
            pla
            sta <cnt
            lda #2
            sta AD_DMA
            clc
            lda cplay_at+2
            adc chunk
            sta cplay_at+2
            bcc .far
            inc cplay_at+1
            bne .far
            inc cplay_at
.far:       sec
            lda cplay_left
            sbc chunk
            sta cplay_left
            bcs .fewer
            dec cplay_left+1
.fewer:     lda #1
            sta streaming
            stz cd_busy
            rts
.none:      stz streaming
            rts
stream_done:
            lda CD_BUS
            and #$F8
            cmp #$D8
            bne .out
            lda cd_busy
            pha
            stz AD_DMA
            jsr result
            pla
            sta cd_busy
            lda #2
            sta streaming
.out:       rts

; Things to be kept

bm_open:    csl
            tma #4
            sta was_there
            lda #$F7
            tam #4
            lda #$48
            sta $1807
            lda #$75
            sta $1807
            lda #$80
            sta $1807
            ldx #3
.name:      lda $8000,x
            cmp .hubm,x
            bne .out
            dex
            bpl .name
            lda #0              ; (which, unlike cla, says so in the flags)
.out:       rts
.hubm:      .db "HUBM"
; Done with it, and A is how it went.
bm_none:    lda #$FF
bm_close:   pha
            lda was_there
            tam #4
            lda CD_FLAGS
            csh
            pla
            cmp #0
            rts

bm_format:  ldy #10
.same:      lda [_ax],y
            cmp .word,y
            bne .no
            dey
            bpl .same
            jsr bm_open
            stz $8000
            tii $8000, $8001, $11
            tii bm_open.hubm, $8000, 4
            lda #$88
            sta $8005
            lda #$10
            sta $8006
            lda #$80
            sta $8007
            cla
            bra bm_close
.no:        lda #1
            rts
.word:      .db "!BM FORMAT!"

bm_free:    jsr bm_open
            bne bm_none
            jsr room
            lda <n
            sta <_cx
            lda <n+1
            sta <_cx+1
            cla
            bra bm_close
; How much there's room for, after its name and so on.
room:       sec
            lda $8004
            sbc $8006
            sta <n
            lda $8005
            sbc $8007
            sta <n+1
            sec
            lda <n
            sbc #$12
            sta <n
            lda <n+1
            sbc #0
            sta <n+1
            bcs .out
            stz <n
            stz <n+1
.out:       rts

; Looks for _ax: ptr is where it is, or where there's nothing more, when carry's set.
bm_find:    lda #$10
            sta <ptr
            lda #$80
            sta <ptr+1
.next:      ldy #1
            lda [ptr],y
            ora [ptr]
            beq .none
            lda <ptr
            clc
            adc #4
            sta <src
            lda <ptr+1
            adc #0
            sta <src+1
            ldy #11
.same:      lda [src],y
            cmp [_ax],y
            bne .on
            dey
            bpl .same
            clc
            rts
.on:        jsr bm_after
            lda <src
            sta <ptr
            lda <src+1
            sta <ptr+1
            cmp #$88
            bcc .next
.none:      sec
            rts
; src is what's after ptr.
bm_after:   ldy #1
            clc
            lda [ptr]
            adc <ptr
            sta <src
            lda [ptr],y
            adc <ptr+1
            sta <src+1
            rts

; Adds up everything that's in it but its first four bytes.
bm_sum:     stz sum
            stz sum+1
            jsr bm_after
            lda <ptr
            clc
            adc #4
            sta <n
            lda <ptr+1
            adc #0
            sta <n+1
.byte:      lda [n]
            clc
            adc sum
            sta sum
            bcc .low
            inc sum+1
.low:       inc <n
            bne .high
            inc <n+1
.high:      lda <n
            cmp <src
            bne .byte
            lda <n+1
            cmp <src+1
            bne .byte
            rts

bm_none2:   jmp bm_none
bm_read:    jsr bm_open
            bne bm_none2
            jsr bm_find
            lda #1
            bcs .close
            jsr bm_sum
            ldy #2
            lda [ptr],y
            clc
            adc sum
            sta sum
            iny
            lda [ptr],y
            adc sum+1
            ora sum
            beq .good
            lda #2
.close:     jmp bm_close
.good:      jsr bm_spot
            jsr bm_fit
.byte:      jsr ad_count
            beq .close
            lda [n]
            sta [src]
            jsr bm_step
            bra .byte

bm_step:    inc <n
            bne .low
            inc <n+1
.low:       inc <src
            bne .high
            inc <src+1
.high:      rts
; n is _dx along what's kept at ptr; src is _bx, and how much is _cx.
bm_spot:    clc
            lda <ptr
            adc #16
            sta <n
            lda <ptr+1
            adc #0
            sta <n+1
            clc
            lda <n
            adc <_dx
            sta <n
            lda <n+1
            adc <_dx+1
            sta <n+1
            tii _bx, src, 2
            tii _cx, left, 2
            rts
; No more than there is of it.
bm_fit:     ldy #1
            sec
            lda [ptr]
            sbc #16
            sta size
            lda [ptr],y
            sbc #0
            sta size+1
            sec
            lda size
            sbc <_dx
            sta size
            lda size+1
            sbc <_dx+1
            sta size+1
            bcs .some
            stz left
            stz left+1
            rts
.some:      lda size
            cmp left
            lda size+1
            sbc left+1
            bcs .out
            tii size, left, 2
.out:       rts

bm_write:   jsr bm_open
            beq *+5
            jmp bm_none2
            ; How big it'll be.
            clc
            lda <_cx
            adc <_dx
            sta want
            lda <_cx+1
            adc <_dx+1
            sta want+1
            clc
            lda want
            adc #16
            sta want
            bcc .size
            inc want+1
.size:      jsr bm_find
            bcs .new
            ldy #1              ; there's room in it already?
            lda [ptr]
            cmp want
            lda [ptr],y
            sbc want+1
            bcs .put
            lda <_dx
            ora <_dx+1
            bne .put
            jsr remove
            jsr bm_find
.new:       jsr room
            lda <n
            cmp <_cx
            lda <n+1
            sbc <_cx+1
            bcs .fits
            lda #5
            jmp bm_close
.fits:      ldy #1
            lda want
            sta [ptr]
            lda want+1
            sta [ptr],y
            iny
            iny
            iny
.name:      phy
            tya
            sec
            sbc #4
            tay
            lda [_ax],y
            ply
            sta [ptr],y
            iny
            cpy #16
            bne .name
            jsr bm_after
            lda <src
            sta $8006
            lda <src+1
            sta $8007
            cla
            sta [src]
            ldy #1
            sta [src],y
.put:       jsr bm_spot
            jsr bm_fit
.byte:      jsr ad_count
            beq .sum
            lda [src]
            sta [n]
            jsr bm_step
            bra .byte
.sum:       jsr bm_sum
            ldy #2
            sec
            cla
            sbc sum
            sta [ptr],y
            iny
            cla
            sbc sum+1
            sta [ptr],y
            cla
            jmp bm_close

bm_delete:  jsr bm_open
            bne .none
            jsr bm_find
            lda #1
            bcs .out
            jsr remove
            cla
.out:       jmp bm_close
.none:      jmp bm_none
; Everything after what's at ptr comes down over it.
remove:     jsr bm_after
            lda <ptr
            sta <n
            lda <ptr+1
            sta <n+1
.byte:      lda [src]
            sta [n]
            lda <src+1
            cmp #$87
            bcc .on
            lda <src
            cmp #$FF
            beq .done
.on:        jsr bm_step
            bra .byte
.done:      ldy #1              ; and find where it ends now
            lda #$10
            sta <ptr
            lda #$80
            sta <ptr+1
.next:      ldy #1
            lda [ptr],y
            ora [ptr]
            beq .end
            jsr bm_after
            lda <src
            sta <ptr
            lda <src+1
            sta <ptr+1
            bra .next
.end:       lda <ptr
            sta $8006
            lda <ptr+1
            sta $8007
            rts

bm_files:   lda #1
            rts

; Everything else

ex_getver:  ldx #3
            cly
            txa
            rts
; Hook A is at X and Y.
ex_setvec:  asl a
            sax
            sta irq2_hook,x
            tya
            sta irq2_hook+1,x
            rts

; Which way each pad's being pushed. Whoever pushes Run and Select together wants to start again.
ex_joysns:  tii joynow, joyold, 5
            lda #1
            sta $1000
            lda #3
            sta $1000
            clx
.pad:       lda #1
            sta $1000
            jsr nothing
            lda $1000
            asl a
            asl a
            asl a
            asl a
            sta joynow,x
            stz $1000
            jsr nothing
            lda $1000
            and #$0F
            ora joynow,x
            eor #$FF
            sta joynow,x
            inx
            cpx #5
            bne .pad
            ldx #4
.new:       lda joynow,x
            eor joyold,x
            and joynow,x
            sta joytrg,x
            dex
            bpl .new
            ; Which of them it matters for is in joyena.
            ldx #4
.held:      lda .which,x
            and joyena
            beq .fine
            lda joynow,x
            and #$0F
            cmp #$0C
            bne .fine
            lda joytrg,x
            and #4
            beq .fine
            jmp [reset_hook]
.fine:      dex
            bpl .held
            rts
.which:     .db 1, 2, 4, 8, 16

ex_scrsiz:  asl a
            asl a
            asl a
            asl a
            and #$70
            sta <tmp
            lda vdc_mwr
            and #$8F
            ora <tmp
            bra set_mwr
ex_dotmod:  and #$0F
            sta <tmp
            lda vdc_mwr
            and #$F0
            ora <tmp
set_mwr:    sta vdc_mwr
            st0 #9
            sta VDC_DL
            st2 #0
            jmp again
; How fast its dots are, and how many letters across and down.
ex_scrmod:  and #3
            cmp #3
            bcc .speed
            lda #2
.speed:     sta vce_cr
            sta $0400
            dex
            stx vdc_hdw
            phy
            tay
            lda .most,y
            sec
            sbc vdc_hdw
            cmp #$80
            ror a
            sta <tmp            ; what's left over, half on each side
            st0 #$0A
            lda .sync,y
            sta VDC_DL
            lda .front,y
            clc
            adc <tmp
            sta VDC_DH
            st0 #$0B
            lda vdc_hdw
            sta VDC_DL
            lda .back,y
            clc
            adc <tmp
            sta VDC_DH
            pla
            cmp #30             ; there's only room for so many
            bcc .rows
            lda #30
.rows:      asl a
            asl a
            asl a
            dec a
            sta vdc_vdw
            st0 #$0C
            st1 #2
            lda #239
            sec
            sbc vdc_vdw
            bcs .tall
            cla
.tall:      lsr a
            clc
            adc #15
            sta VDC_DH
            st0 #$0D
            lda vdc_vdw
            sta VDC_DL
            st2 #0
            st0 #$0E
            st1 #$FF
            st2 #0
            lda vdc_mwr
            and #$F0
            ldx vce_cr
            cpx #2
            beq *+5
            jmp set_mwr
            ora #$0A
            jmp set_mwr
.most:      .db 31, 43, 63
.sync:      .db 2, 3, 5
.front:     .db 2, 4, 11
.back:      .db 4, 3, 3
again:      lda <vdc_reg
            sta VDC_AR
            rts

ex_imode:   and #3
            asl a
            asl a
            asl a
            sta <tmp
            lda <vdc_crh
            and #$E7
            ora <tmp
            sta <vdc_crh
            bra control
ex_rcron:   smb2 <vdc_crl
            bra control
ex_rcroff:  rmb2 <vdc_crl
            bra control
ex_irqon:   smb3 <vdc_crl
            bra control
ex_irqoff:  rmb3 <vdc_crl
control:    st0 #5
            lda <vdc_crl
            sta VDC_DL
            lda <vdc_crh
            sta VDC_DH
            bra again
ex_bgon:    smb7 <vdc_crl
            rts
ex_bgoff:   rmb7 <vdc_crl
            rts
ex_dspon:   smb7 <vdc_crl
ex_spron:   smb6 <vdc_crl
            rts
ex_dspoff:  rmb7 <vdc_crl
ex_sproff:  rmb6 <vdc_crl
            rts

ex_vsync:   lda irq_cnt
.wait:      cmp irq_cnt
            beq .wait
            stz irq_cnt
            rts

ex_dmamod:  sta vdc_dcr
            st0 #$0F
            sta VDC_DL
            st2 #0
            bra again
ex_sprdma:  st0 #$13
            lda satb_addr
            sta VDC_DL
            lda satb_addr+1
            sta VDC_DH
            bra again
ex_satclr:  lda satb_addr
            ldx satb_addr+1
            jsr ex_setwrt
            cly
.word:      st1 #0
            st2 #0
            dey
            bne .word
            rts
; One sprite, from what's in memory for it.
ex_sprput:  lda sprptr
            asl a
            asl a
            php
            clc
            adc satb_addr
            tay
            lda satb_addr+1
            adc #0
            plp
            adc #0
            tax
            tya
            jsr ex_setwrt
            tia spryl, VDC_DL, 8
            rts
ex_setrcr:  st0 #6
            sta VDC_DL
            stx VDC_DH
            jmp again
ex_setred:  st0 #1
            sta VDC_DL
            stx VDC_DH
            bra data
ex_setwrt:  st0 #0
            sta VDC_DL
            stx VDC_DH
data:       pha
            lda #2
            sta <vdc_reg
            sta VDC_AR
            pla
            rts

; Colours, a palette or more at a time, while nothing's being drawn.
ex_colorcmd:
            lda color_cmd
            beq .out
            lda #$E3            ; tia
            sta upload
            lda #$04
            sta upload+3
            sta upload+4
            lda #$60
            sta upload+7
            lda bgc_len
            beq .sprites
            stz $0402
            stz $0403
            ldx bgc_ptr
            ldy bgc_ptr+1
            jsr .send
.sprites:   lda sprc_len
            beq .done
            stz $0402
            ldx #1
            stx $0403
            ldx sprc_ptr
            ldy sprc_ptr+1
            jsr .send
.done:      stz color_cmd
.out:       rts
.send:      stx upload+1
            sty upload+2
            stz upload+6
            asl a
            asl a
            asl a
            asl a
            rol upload+6
            asl a
            rol upload+6
            sta upload+5
            jmp upload

; There's no Japanese: only what's in ASCII, twice as wide. Carry's set for anything else.
ex_getfnt:  sec
            lda #1
            rts

; Is there more memory? There's 192K of it, from bank $68.
ex_memopen: lda $18C1
            cmp #$AA
            bne .no
            lda $18C2
            cmp #$55
            bne .no
            lda #$68
            ldx #$83
            clc
            rts
.no:        cla
            clx
            sec
            rts

ex_binbcd:  phx
            ldx #$FF
            sec
.tens:      inx
            sbc #10
            bcs .tens
            adc #10
            sta spare
            txa
            asl a
            asl a
            asl a
            asl a
            ora spare
            plx
            rts
ex_bcdbin:  pha
            and #$F0
            lsr a
            sta spare           ; eight times it
            lsr a
            lsr a
            clc
            adc spare           ; ten
            sta spare
            pla
            and #$0F
            clc
            adc spare
            rts

ex_rnd:     lsr rndseed+1
            ror rndseed
            bcc .out
            lda rndseed+1
            eor #$B4
            sta rndseed+1
.out:       lda rndseed
            bne .some
            inc rndseed
.some:      rts

; _al by _bl, into _cx.
ma_mul8u:   lda <_al
            sta <n
            cla
            stz <_cl
            ldx #8
.bit:       lsr <n
            bcc .no
            clc
            adc <_bl
.no:        ror a
            ror <_cl
            dex
            bne .bit
            sta <_ch
            rts
ma_mul8s:   jsr ma_mul8u
            bbr7 <_al, .a
            sec
            lda <_ch
            sbc <_bl
            sta <_ch
.a:         bbr7 <_bl, .b
            sec
            lda <_ch
            sbc <_al
            sta <_ch
.b:         rts
; _ax by _bx, into _dx and _cx.
ma_mul16u:  tii _ax, n, 2
            stz <_cx
            stz <_cx+1
            stz <_dx
            stz <_dx+1
            ldx #16
.bit:       lsr <n+1
            ror <n
            bcc .no
            clc
            lda <_dx
            adc <_bx
            sta <_dx
            lda <_dx+1
            adc <_bx+1
            sta <_dx+1
.no:        ror <_dx+1
            ror <_dx
            ror <_cx+1
            ror <_cx
            dex
            bne .bit
            rts
ma_mul16s:  jsr ma_mul16u
            bbr7 <_ah, .a
            sec
            lda <_dx
            sbc <_bx
            sta <_dx
            lda <_dx+1
            sbc <_bx+1
            sta <_dx+1
.a:         bbr7 <_bh, .b
            sec
            lda <_dx
            sbc <_ax
            sta <_dx
            lda <_dx+1
            sbc <_ax+1
            sta <_dx+1
.b:         rts
; _ax over _bx: how many times is in _cx, and what's left in _dx.
ma_div16u:  tii _ax, _cx, 2
            stz <_dx
            stz <_dx+1
            ldx #16
.bit:       asl <_cx
            rol <_cx+1
            rol <_dx
            rol <_dx+1
            sec
            lda <_dx
            sbc <_bx
            tay
            lda <_dx+1
            sbc <_bx+1
            bcc .no
            sty <_dx
            sta <_dx+1
            inc <_cx
.no:        dex
            bne .bit
            rts
ma_div16s:  lda <_ah
            eor <_bh
            pha
            lda <_ah
            pha
            bbr7 <_ah, .a
            ldx #LOW(_ax)
            jsr minus
.a:         bbr7 <_bh, .b
            ldx #LOW(_bx)
            jsr minus
.b:         jsr ma_div16u
            pla
            bpl .left
            ldx #LOW(_dx)
            jsr minus
.left:      pla
            bpl .out
            ldx #LOW(_cx)
            jsr minus
.out:       rts
minus:      sec
            cla
            sbc <0,x
            sta <0,x
            cla
            sbc <1,x
            sta <1,x
            rts
; _al in base _bl: the first figure's in _cl, and the last in _dl.
ma_cbasis:  stz <_cl
            lda <_al
            sec
.more:      sbc <_bl
            bcc .out
            inc <_cl
            bra .more
.out:       adc <_bl
            sta <_dl
            rts

; No sound from any of the six.
quiet:      ldx #5
.voice:     stx $0800
            stz $0804
            stz $0807
            dex
            bpl .voice
            stz $0801
            stz $0809
            cla
            rts

            .fillto $FFF4, $FF
            .db 3               ; which it is
            .db $80             ; and the first bank of the CD's memory
            .dw Irq2, Irq1, Timer, Nmi, Start

            .bank 1
            .org $4000
