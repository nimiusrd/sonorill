# Independent replication and regression · 独立検証と回帰

N includes abstentions, L includes all cases with a mode label. T = correct tonic, U = unknown (both /N). K = exact key, P = parallel error, R = relative error (all /L). C = correct for the label, W = decided error. CW is C→W. M/m = major/minor. Short <8 s. Rows overlap.

未判定を含む全件 N、長短ラベル付き全件 L。T は主音正解、U は未判定（分母 N）。K は完全一致、P は同主調誤り、R は平行調誤り（分母 L）。C はラベルの範囲で正解、W は判定した誤り。CW は C→W。M/m は長調/短調。短尺は8秒未満。各行は重複します。

Target = one major third + flat sixth + flat seventh. Paired = same without the seventh. For minor slices replace the third only. Target は長3度1回＋短6度＋短7度、paired は対応する短7度なし。短調側は3度を短3度に置換。

`a60133ad1b199fcfc1546586e7c01adeeac48fda` → span `c5cd8cb7a58f1f2be3fc217527fd16e0dc785321` · output SHA-256 `145fc5ca1c6ee9dd3c75b319a7aeefdb1b6c64017314de6051129efaa2ff1475`

M→m and m→M count parallel errors by reference mode except in the prediction-change table. M→m、m→M は予測変更の表を除き正解ラベルから見た同主調誤り。

## Independent · 独立検証

| Group | N | L | T | K | U | P | R | CW | CU | WC | WU | UC | UW |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| all | 48000 | 47232 | 23972→23972 | 18255→18922 | 23186→23186 | 5322→4655 | 74→74 | 0 | 0 | 667 | 0 | 0 | 0 |
| all/long | 24000 | 23616 | 9947→9947 | 7973→8145 | 13270→13270 | 1856→1684 | 49→49 | 0 | 0 | 172 | 0 | 0 | 0 |
| all/major | 23616 | 23616 | 11437→11437 | 6701→7368 | 11639→11639 | 4736→4069 | 74→74 | 0 | 0 | 667 | 0 | 0 | 0 |
| all/minor | 23616 | 23616 | 12140→12140 | 11554→11554 | 11174→11174 | 586→586 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| all/short | 24000 | 23616 | 14025→14025 | 10282→10777 | 9916→9916 | 3466→2971 | 25→25 | 0 | 0 | 495 | 0 | 0 | 0 |
| all/tonic-only | 768 | 0 | 395→395 | — | 373→373 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| fifth-only | 192 | 0 | 40→40 | — | 152→152 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| harmonic | 768 | 768 | 691→691 | 558→560 | 77→77 | 133→131 | 0→0 | 0 | 0 | 2 | 0 | 0 | 0 |
| harmonic/long | 384 | 384 | 325→325 | 269→270 | 59→59 | 56→55 | 0→0 | 0 | 0 | 1 | 0 | 0 | 0 |
| harmonic/major | 384 | 384 | 341→341 | 231→233 | 43→43 | 110→108 | 0→0 | 0 | 0 | 2 | 0 | 0 | 0 |
| harmonic/minor | 384 | 384 | 350→350 | 327→327 | 34→34 | 23→23 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| harmonic/short | 384 | 384 | 366→366 | 289→290 | 18→18 | 77→76 | 0→0 | 0 | 0 | 1 | 0 | 0 | 0 |
| mixed | 384 | 0 | 304→304 | — | 80→80 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| mixed/long | 192 | 0 | 112→112 | — | 80→80 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| mixed/short | 192 | 0 | 192→192 | — | 0→0 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| mixed/tonic-only | 384 | 0 | 304→304 | — | 80→80 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| no-b7 | 15360 | 15360 | 7460→7460 | 6216→6273 | 7688→7688 | 1244→1187 | 0→0 | 0 | 0 | 57 | 0 | 0 | 0 |
| no-b7/major | 7680 | 7680 | 3680→3680 | 2873→2930 | 3894→3894 | 807→750 | 0→0 | 0 | 0 | 57 | 0 | 0 | 0 |
| no-b7/minor | 7680 | 7680 | 3780→3780 | 3343→3343 | 3794→3794 | 437→437 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| no-third | 192 | 0 | 51→51 | — | 141→141 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| open | 384 | 0 | 91→91 | — | 293→293 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| open/long | 192 | 0 | 6→6 | — | 186→186 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| open/short | 192 | 0 | 85→85 | — | 107→107 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| open/tonic-only | 384 | 0 | 91→91 | — | 293→293 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| paired | 3072 | 3072 | 1428→1428 | 968→968 | 1592→1592 | 460→460 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/absent | 3072 | 3072 | 1428→1428 | 968→968 | 1592→1592 | 460→460 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/broken | 1536 | 1536 | 732→732 | 516→516 | 784→784 | 216→216 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/flat-loud | 1536 | 1536 | 748→748 | 475→475 | 736→736 | 273→273 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/flat-quiet | 1536 | 1536 | 680→680 | 493→493 | 856→856 | 187→187 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/major | 1536 | 1536 | 693→693 | 280→280 | 817→817 | 413→413 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/minor | 1536 | 1536 | 735→735 | 688→688 | 775→775 | 47→47 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/soft | 1536 | 1536 | 728→728 | 437→437 | 784→784 | 291→291 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/strong | 1536 | 1536 | 700→700 | 531→531 | 808→808 | 169→169 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/together | 1536 | 1536 | 696→696 | 452→452 | 808→808 | 244→244 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/major/long | 768 | 768 | 297→297 | 133→133 | 445→445 | 164→164 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| paired/major/short | 768 | 768 | 396→396 | 147→147 | 372→372 | 249→249 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel | 46080 | 46080 | 22590→22590 | 17401→18066 | 22722→22722 | 5189→4524 | 0→0 | 0 | 0 | 665 | 0 | 0 | 0 |
| parallel/long | 23040 | 23040 | 9373→9373 | 7573→7744 | 12933→12933 | 1800→1629 | 0→0 | 0 | 0 | 171 | 0 | 0 | 0 |
| parallel/major | 23040 | 23040 | 10992→10992 | 6366→7031 | 11582→11582 | 4626→3961 | 0→0 | 0 | 0 | 665 | 0 | 0 | 0 |
| parallel/minor | 23040 | 23040 | 11598→11598 | 11035→11035 | 11140→11140 | 563→563 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel/short | 23040 | 23040 | 13217→13217 | 9828→10322 | 9789→9789 | 3389→2895 | 0→0 | 0 | 0 | 494 | 0 | 0 | 0 |
| parallel/major/long | 11520 | 11520 | 4532→4532 | 2961→3132 | 6556→6556 | 1571→1400 | 0→0 | 0 | 0 | 171 | 0 | 0 | 0 |
| parallel/major/short | 11520 | 11520 | 6460→6460 | 3405→3899 | 5026→5026 | 3055→2561 | 0→0 | 0 | 0 | 494 | 0 | 0 | 0 |
| parallel/minor/long | 11520 | 11520 | 4841→4841 | 4612→4612 | 6377→6377 | 229→229 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel/minor/short | 11520 | 11520 | 6757→6757 | 6423→6423 | 4763→4763 | 334→334 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative | 384 | 384 | 296→296 | 296→296 | 14→14 | 0→0 | 74→74 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/long | 192 | 192 | 131→131 | 131→131 | 12→12 | 0→0 | 49→49 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/major | 192 | 192 | 104→104 | 104→104 | 14→14 | 0→0 | 74→74 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/minor | 192 | 192 | 192→192 | 192→192 | 0→0 | 0→0 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/short | 192 | 192 | 165→165 | 165→165 | 2→2 | 0→0 | 25→25 | 0 | 0 | 0 | 0 | 0 | 0 |
| target | 6144 | 6144 | 2962→2962 | 1541→1599 | 3077→3077 | 1421→1363 | 0→0 | 0 | 0 | 58 | 0 | 0 | 0 |
| target/broken | 3072 | 3072 | 1517→1517 | 784→835 | 1515→1515 | 733→682 | 0→0 | 0 | 0 | 51 | 0 | 0 | 0 |
| target/flat-loud | 3072 | 3072 | 1527→1527 | 774→778 | 1440→1440 | 753→749 | 0→0 | 0 | 0 | 4 | 0 | 0 | 0 |
| target/flat-quiet | 3072 | 3072 | 1435→1435 | 767→821 | 1637→1637 | 668→614 | 0→0 | 0 | 0 | 54 | 0 | 0 | 0 |
| target/loud | 3072 | 3072 | 1480→1480 | 745→779 | 1539→1539 | 735→701 | 0→0 | 0 | 0 | 34 | 0 | 0 | 0 |
| target/major | 3072 | 3072 | 1480→1480 | 59→117 | 1539→1539 | 1421→1363 | 0→0 | 0 | 0 | 58 | 0 | 0 | 0 |
| target/minor | 3072 | 3072 | 1482→1482 | 1482→1482 | 1538→1538 | 0→0 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| target/quiet | 3072 | 3072 | 1482→1482 | 796→820 | 1538→1538 | 686→662 | 0→0 | 0 | 0 | 24 | 0 | 0 | 0 |
| target/soft | 3072 | 3072 | 1490→1490 | 753→763 | 1536→1536 | 737→727 | 0→0 | 0 | 0 | 10 | 0 | 0 | 0 |
| target/strong | 3072 | 3072 | 1472→1472 | 788→836 | 1541→1541 | 684→636 | 0→0 | 0 | 0 | 48 | 0 | 0 | 0 |
| target/together | 3072 | 3072 | 1445→1445 | 757→764 | 1562→1562 | 688→681 | 0→0 | 0 | 0 | 7 | 0 | 0 | 0 |
| target/major/long | 1536 | 1536 | 640→640 | 34→72 | 843→843 | 606→568 | 0→0 | 0 | 0 | 38 | 0 | 0 | 0 |
| target/major/short | 1536 | 1536 | 840→840 | 25→45 | 696→696 | 815→795 | 0→0 | 0 | 0 | 20 | 0 | 0 | 0 |
| with-b7 | 30720 | 30720 | 15130→15130 | 11185→11793 | 15034→15034 | 3945→3337 | 0→0 | 0 | 0 | 608 | 0 | 0 | 0 |
| with-b7/major | 15360 | 15360 | 7312→7312 | 3493→4101 | 7688→7688 | 3819→3211 | 0→0 | 0 | 0 | 608 | 0 | 0 | 0 |
| with-b7/minor | 15360 | 15360 | 7818→7818 | 7692→7692 | 7346→7346 | 126→126 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |

### Factors and directions · 条件と誤判定の方向

| Slice | N / mode | Major K | Minor K | M→m | m→M | CW CU WC WU UC UW |
| --- | --- | --- | --- | --- | --- | --- |
| parallel | 23040 | 6366→7031 | 11035→11035 | 4626→3961 | 563→563 | 0 0 665 0 0 0 |
| no-b7 | 7680 | 2873→2930 | 3343→3343 | 807→750 | 437→437 | 0 0 57 0 0 0 |
| target | 3072 | 59→117 | 1482→1482 | 1421→1363 | 0→0 | 0 0 58 0 0 0 |
| paired | 1536 | 280→280 | 688→688 | 413→413 | 47→47 | 0 0 0 0 0 0 |
| relative | 192 | 104→104 | 192→192 | 0→0 | 0→0 | 0 0 0 0 0 0 |
| harmonic | 384 | 231→233 | 327→327 | 110→108 | 23→23 | 0 0 2 0 0 0 |
| one | 11520 | 2302→2688 | 4905→4905 | 2854→2468 | 428→428 | 0 0 386 0 0 0 |
| three | 11520 | 4064→4343 | 6130→6130 | 1772→1493 | 135→135 | 0 0 279 0 0 0 |
| strong | 11520 | 4109→4459 | 5900→5900 | 1582→1232 | 190→190 | 0 0 350 0 0 0 |
| soft | 11520 | 2257→2572 | 5135→5135 | 3044→2729 | 373→373 | 0 0 315 0 0 0 |
| together | 11520 | 2427→2602 | 4993→4993 | 2571→2396 | 308→308 | 0 0 175 0 0 0 |
| broken | 11520 | 3939→4429 | 6042→6042 | 2055→1565 | 255→255 | 0 0 490 0 0 0 |
| seventh/absent | 7680 | 2873→2930 | 3343→3343 | 807→750 | 437→437 | 0 0 57 0 0 0 |
| seventh/quiet | 7680 | 2034→2189 | 3790→3790 | 1642→1487 | 114→114 | 0 0 155 0 0 0 |
| seventh/loud | 7680 | 1459→1912 | 3902→3902 | 2177→1724 | 12→12 | 0 0 453 0 0 0 |
| sixth/none | 4608 | 1303→1477 | 2201→2201 | 853→679 | 64→64 | 0 0 174 0 0 0 |
| sixth/flat-quiet | 4608 | 912→1047 | 2286→2286 | 1318→1183 | 41→41 | 0 0 135 0 0 0 |
| sixth/flat-loud | 4608 | 586→641 | 2445→2445 | 1744→1689 | 21→21 | 0 0 55 0 0 0 |
| sixth/natural-quiet | 4608 | 1659→1863 | 2112→2112 | 510→306 | 126→126 | 0 0 204 0 0 0 |
| sixth/natural-loud | 4608 | 1906→2003 | 1991→1991 | 201→104 | 311→311 | 0 0 97 0 0 0 |
| target/quiet | 1536 | 55→79 | 741→741 | 686→662 | 0→0 | 0 0 24 0 0 0 |
| target/loud | 1536 | 4→38 | 741→741 | 735→701 | 0→0 | 0 0 34 0 0 0 |
| target/strong | 1536 | 51→99 | 737→737 | 684→636 | 0→0 | 0 0 48 0 0 0 |
| target/soft | 1536 | 8→18 | 745→745 | 737→727 | 0→0 | 0 0 10 0 0 0 |
| target/together | 1536 | 34→41 | 723→723 | 688→681 | 0→0 | 0 0 7 0 0 0 |
| target/broken | 1536 | 25→76 | 759→759 | 733→682 | 0→0 | 0 0 51 0 0 0 |
| target/flat-quiet | 1536 | 49→103 | 718→718 | 668→614 | 0→0 | 0 0 54 0 0 0 |
| target/flat-loud | 1536 | 10→14 | 764→764 | 753→749 | 0→0 | 0 0 4 0 0 0 |

### Families · 系列別の遷移

Row to column order C, W, U. Target rows include major only. 基準→候補を C、W、U の順で行列表示。target 行は長調のみ。

| Family | N | T | K | U | M→m | m→M | CC CW CU | WC WW WU | UC UW UU |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| family/harmonic-25 | 384 | 373→373 | 301→301 | 11→11 | 66→66 | 6→6 | 301 0 0 | 0 72 0 | 0 0 11 |
| family/harmonic-27 | 384 | 318→318 | 257→259 | 66→66 | 44→42 | 17→17 | 257 0 0 | 2 59 0 | 0 0 66 |
| family/mixed-29 | 192 | 152→152 | — | 40→40 | — | — | 152 0 0 | 0 0 0 | 0 0 40 |
| family/mixed-31 | 192 | 152→152 | — | 40→40 | — | — | 152 0 0 | 0 0 0 | 0 0 40 |
| family/open-33 | 192 | 10→10 | — | 182→182 | — | — | 10 0 0 | 0 0 0 | 0 0 182 |
| family/open-35 | 192 | 81→81 | — | 111→111 | — | — | 81 0 0 | 0 0 0 | 0 0 111 |
| family/parallel-01 | 5760 | 344→344 | 313→320 | 5416→5416 | 28→21 | 3→3 | 313 0 0 | 7 24 0 | 0 0 5416 |
| family/parallel-03 | 5760 | 963→963 | 693→745 | 4797→4797 | 212→160 | 58→58 | 693 0 0 | 52 218 0 | 0 0 4797 |
| family/parallel-05 | 5760 | 5586→5586 | 4612→4686 | 153→153 | 901→827 | 73→73 | 4612 0 0 | 74 921 0 | 0 0 153 |
| family/parallel-07 | 5760 | 4391→4391 | 3103→3295 | 962→962 | 1174→982 | 114→114 | 3103 0 0 | 192 1503 0 | 0 0 962 |
| family/parallel-09 | 5760 | 572→572 | 553→556 | 5188→5188 | 18→15 | 1→1 | 553 0 0 | 3 16 0 | 0 0 5188 |
| family/parallel-11 | 5760 | 762→762 | 535→577 | 4998→4998 | 167→125 | 60→60 | 535 0 0 | 42 185 0 | 0 0 4998 |
| family/parallel-13 | 5760 | 4366→4366 | 3255→3363 | 1054→1054 | 1002→894 | 109→109 | 3255 0 0 | 108 1343 0 | 0 0 1054 |
| family/parallel-15 | 5760 | 5606→5606 | 4337→4524 | 154→154 | 1124→937 | 145→145 | 4337 0 0 | 187 1082 0 | 0 0 154 |
| family/relative-17 | 96 | 65→65 | 65→65 | 1→1 | 0→0 | 0→0 | 65 0 0 | 0 30 0 | 0 0 1 |
| family/relative-19 | 96 | 73→73 | 73→73 | 13→13 | 0→0 | 0→0 | 73 0 0 | 0 10 0 | 0 0 13 |
| family/relative-21 | 96 | 84→84 | 84→84 | 0→0 | 0→0 | 0→0 | 84 0 0 | 0 12 0 | 0 0 0 |
| family/relative-23 | 96 | 74→74 | 74→74 | 0→0 | 0→0 | 0→0 | 74 0 0 | 0 22 0 | 0 0 0 |
| target/parallel-01/major | 384 | 8→8 | 0→0 | 376→376 | 8→8 | — | 0 0 0 | 0 8 0 | 0 0 376 |
| target/parallel-03/major | 384 | 48→48 | 1→8 | 336→336 | 47→40 | — | 1 0 0 | 7 40 0 | 0 0 336 |
| target/parallel-05/major | 384 | 384→384 | 15→34 | 0→0 | 369→350 | — | 15 0 0 | 19 350 0 | 0 0 0 |
| target/parallel-07/major | 384 | 296→296 | 1→11 | 54→54 | 295→285 | — | 1 0 0 | 10 319 0 | 0 0 54 |
| target/parallel-09/major | 384 | 4→4 | 0→0 | 380→380 | 4→4 | — | 0 0 0 | 0 4 0 | 0 0 380 |
| target/parallel-11/major | 384 | 46→46 | 1→5 | 338→338 | 45→41 | — | 1 0 0 | 4 41 0 | 0 0 338 |
| target/parallel-13/major | 384 | 315→315 | 3→3 | 50→50 | 312→312 | — | 3 0 0 | 0 331 0 | 0 0 50 |
| target/parallel-15/major | 384 | 379→379 | 38→56 | 5→5 | 341→323 | — | 38 0 0 | 18 323 0 | 0 0 5 |

### Adding only a flat seventh · 短7度だけを追加

Within each version, compare the same 1,536 major controls to the two levels. Transitions here mean absent → present. 同じ1,536件を各版内で比較。この表だけは短7度なし→ありの遷移。

| Version | Level | N | T | K | U | M→m | CW CU WC WU UC UW |
| --- | --- | --- | --- | --- | --- | --- | --- |
| baseline | quiet | 1536 | 693→741 | 280→55 | 817→769 | 413→686 | 237 1 0 0 13 36 |
| baseline | loud | 1536 | 693→739 | 280→4 | 817→770 | 413→735 | 271 5 0 3 0 55 |
| candidate | quiet | 1536 | 693→741 | 280→79 | 817→769 | 413→662 | 215 1 0 0 15 34 |
| candidate | loud | 1536 | 693→739 | 280→38 | 817→770 | 413→701 | 238 5 0 3 1 54 |

### At the reference tonic · 正解主音での成分

Means on cases reaching the final comparison at that tonic. Each pitch is a centered, normalized correlation contribution. The b7 column is distinct from the −2p vote. Final Δ is the last comparison minus the scored gap signed toward major, even when it does not pass +0.01 for the rival. The comparisons are alternatives.

正解主音で最終比較まで進んだ件の平均。各音は中心化・正規化後の相関寄与。b7 と短7度票 −2p は別。Final Δ は長調を正にした最後の比較値と補正前の長短差の差。反転に届かなかった試行も含み、各票は合算しません。

| Slice | N | 1 | b2 | 2 | b3 | 3 | 4 | #4 | 5 | b6 | 6 | b7 | 7 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| baseline/absent | 693 | -0.051245 | +0.001388 | -0.003579 | +0.153610 | -0.076116 | -0.005330 | +0.002684 | +0.022896 | -0.011624 | -0.081298 | +0.005453 | -0.016147 |
| baseline/quiet | 741 | -0.051493 | +0.001451 | -0.003021 | +0.162636 | -0.082369 | -0.005091 | +0.002854 | +0.022967 | -0.008408 | -0.086845 | +0.003471 | -0.016617 |
| baseline/loud | 739 | -0.051542 | +0.001534 | -0.002548 | +0.166943 | -0.087878 | -0.004913 | +0.002939 | +0.022411 | -0.006281 | -0.089959 | +0.001919 | -0.017011 |
| candidate/absent | 693 | -0.051245 | +0.001388 | -0.003579 | +0.153610 | -0.076116 | -0.005330 | +0.002684 | +0.022896 | -0.011624 | -0.081298 | +0.005453 | -0.016147 |
| candidate/quiet | 741 | -0.051493 | +0.001451 | -0.003021 | +0.162636 | -0.082369 | -0.005091 | +0.002854 | +0.022967 | -0.008408 | -0.086845 | +0.003471 | -0.016617 |
| candidate/loud | 739 | -0.051542 | +0.001534 | -0.002548 | +0.166943 | -0.087878 | -0.004913 | +0.002939 | +0.022411 | -0.006281 | -0.089959 | +0.001919 | -0.017011 |

| Slice | N | Correlation | Relative | −2p | Before | Final Δ | Final M−m |
| --- | --- | --- | --- | --- | --- | --- | --- |
| baseline/absent | 693 | -0.059307 | -0.035157 | -0.036004 | -0.130469 | +0.059057 | -0.071412 |
| baseline/quiet | 741 | -0.060463 | -0.038056 | -0.160422 | -0.258942 | +0.058464 | -0.200478 |
| baseline/loud | 739 | -0.064386 | -0.046023 | -0.224243 | -0.334652 | +0.059267 | -0.275385 |
| candidate/absent | 693 | -0.059307 | -0.035157 | -0.036004 | -0.130469 | +0.058412 | -0.072056 |
| candidate/quiet | 741 | -0.060463 | -0.038056 | -0.160422 | -0.258942 | +0.109899 | -0.149042 |
| candidate/loud | 739 | -0.064386 | -0.046023 | -0.224243 | -0.334652 | +0.146389 | -0.188263 |

### Direction and confidence · 長短変更と確信度

Direction counts predictions even for tonic-only labels and wrong tonics. Confidence counts cover every input. 長短の変更は主音のみのラベルや主音違いも含む予測の変化。確信度は全入力を集計。

| Task | N | M→m | m→M | Tonic or U change | Confidence ↓ | Unchanged | Confidence ↑ |
| --- | --- | --- | --- | --- | --- | --- | --- |
| all | 48000 | 0 | 667 | 0 | 530 | 47470 | 0 |
| fifth-only | 192 | 0 | 0 | 0 | 0 | 192 | 0 |
| harmonic | 768 | 0 | 2 | 0 | 2 | 766 | 0 |
| mixed | 384 | 0 | 0 | 0 | 0 | 384 | 0 |
| no-third | 192 | 0 | 0 | 0 | 0 | 192 | 0 |
| open | 384 | 0 | 0 | 0 | 0 | 384 | 0 |
| parallel | 46080 | 0 | 665 | 0 | 528 | 45552 | 0 |
| relative | 384 | 0 | 0 | 0 | 0 | 384 | 0 |

### Stability · 安定性

Seam, gain and tracking use all 48,000 cases. The last three columns compare each version with its own final mode challenges disabled on the parallel panel. 切れ目・音量・移調の分母は48,000件。最後の3列は同主調で各版の最終比較を全て無効にした場合との差。

| Version | Seam | Gain | −2 | +2 | Parallel flips | Saved | Lost |
| --- | --- | --- | --- | --- | --- | --- | --- |
| baseline | 48000 | 48000 | 19229 | 19229 | 2382 | 1943 | 439 |
| candidate | 48000 | 48000 | 19347 | 19347 | 3047 | 2608 | 439 |

### Seventh-only bound · 短7度だけを戻す場合の上限

For parallel-minor errors reaching the comparison without an earlier reversal, even a full refund requires −gap + 2p ≥ 0.01. This bound ignores eligibility and attenuation. Peak and span use > 1/2. This diagnostic does not select a build.

同主短調の誤りのうち既存の反転がなく比較まで進んだ例で、短7度票を全額取り除いても −gap + 2p が 0.01 に届かなければ反転できません。上限は適格条件と減衰を無視。強は長短差が1/2超。集計は固定後の診断専用です。

| Slice | M→m | Compared | Below threshold | Upper bound | Within bound and span strong | Corrected |
| --- | --- | --- | --- | --- | --- | --- |
| #9 | 422 | 422 | 408 | 14 | 14 | 10 |
| #9 peak weak | 226 | 226 | 221 | 5 | 5 | 4 |
| #9 peak strong | 196 | 196 | 187 | 9 | 9 | 6 |
| Independent | 1421 | 1421 | 1342 | 79 | 78 | 58 |
| Independent peak weak | 739 | 739 | 692 | 47 | 47 | 32 |
| Independent peak strong | 682 | 682 | 650 | 32 | 31 | 26 |

## PR #9 · 768

| Group | N | Exact | Parallel minor | Other tonic | U |
| --- | --- | --- | --- | --- | --- |
| Minor | 422 | 10 | 412 | 0 | 0 |
| Unknown | 346 | 0 | 0 | 0 | 346 |
| <3 notes | 249 | 0 | 0 | 0 | 249 |
| No triad | 97 | 0 | 0 | 0 | 97 |

Strong means contrast > 1/2. Hits and runs give mean window counts in the dominant pass, ordered as minor third / major third. 強は長短差が1/2超。窓数と最長連続窓数は重みの大きい側での平均、短3度/長3度の順。

| Peak | Span | N | Hits m/M | Longest m/M | Median gap | Gap > 0.1775 | Recovered |
| --- | --- | --- | --- | --- | --- | --- | --- |
| weak | weak | 42 | 0.24/0.52 | 0.21/0.40 | 0.42596 | 42 | 0 |
| weak | strong | 184 | 0.41/4.46 | 0.30/4.11 | 0.33183 | 182 | 4 |
| strong | weak | 9 | 0.33/1.89 | 0.22/1.33 | 0.39740 | 9 | 0 |
| strong | strong | 187 | 0.32/5.87 | 0.24/5.43 | 0.31285 | 184 | 6 |

### Remaining within the bound · 上限内で残った誤り

The full return of 2p would reach +0.01 on these #9 cases, but the actual comparison does not. #9 で 2p を全て戻せば +0.01 に届くが、実際の比較では届かなかった ID。

| ID | Minor third | Major third | Span | −gap + 2p | Actual M−m |
| --- | --- | --- | --- | --- | --- |
| parallel-07/0/M/short/14 | 0.001110 | 0.012819 | 0.961167 | +0.023789 | +0.000117 |
| parallel-07/0/M/short/30 | 0.001275 | 0.019117 | 0.975221 | +0.025357 | -0.000252 |
| parallel-07/5/M/short/30 | 0.000950 | 0.020303 | 0.974906 | +0.011807 | -0.007119 |
| parallel-07/6/M/long/30 | 0.000887 | 0.019240 | 0.971891 | +0.017097 | -0.000762 |

### At the reference tonic · 正解主音での成分

Means on cases reaching the final comparison at that tonic. Each pitch is a centered, normalized correlation contribution. The b7 column is distinct from the −2p vote. Final Δ is the last comparison minus the scored gap signed toward major, even when it does not pass +0.01 for the rival. The comparisons are alternatives.

正解主音で最終比較まで進んだ件の平均。各音は中心化・正規化後の相関寄与。b7 と短7度票 −2p は別。Final Δ は長調を正にした最後の比較値と補正前の長短差の差。反転に届かなかった試行も含み、各票は合算しません。

| Slice | N | 1 | b2 | 2 | b3 | 3 | 4 | #4 | 5 | b6 | 6 | b7 | 7 |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| #9 | 422 | -0.052150 | +0.001750 | -0.001765 | +0.158753 | -0.073323 | -0.002969 | +0.002751 | +0.023454 | -0.020280 | -0.085610 | +0.002719 | -0.018364 |
| weak/weak | 42 | -0.048490 | +0.001760 | -0.002163 | +0.147034 | -0.140323 | -0.002865 | +0.002867 | +0.035531 | -0.019317 | -0.078305 | +0.002487 | -0.017132 |
| weak/strong | 184 | -0.051900 | +0.001883 | -0.003139 | +0.169453 | -0.062870 | -0.004100 | +0.002929 | +0.019846 | -0.028012 | -0.091617 | +0.002536 | -0.018284 |
| strong/weak | 9 | -0.050851 | +0.001455 | +0.001091 | +0.136841 | -0.120832 | -0.000571 | +0.002332 | +0.037485 | -0.002045 | -0.073451 | +0.003163 | -0.017212 |
| strong/strong | 187 | -0.053281 | +0.001632 | -0.000462 | +0.151912 | -0.066274 | -0.001996 | +0.002571 | +0.023616 | -0.013765 | -0.081927 | +0.002930 | -0.018775 |
| new | 422 | -0.052150 | +0.001750 | -0.001765 | +0.158753 | -0.073323 | -0.002969 | +0.002751 | +0.023454 | -0.020280 | -0.085610 | +0.002719 | -0.018364 |

| Slice | N | Correlation | Relative | −2p | Before | Final Δ | Final M−m |
| --- | --- | --- | --- | --- | --- | --- | --- |
| #9 | 422 | -0.065033 | -0.048283 | -0.219542 | -0.332858 | +0.041062 | -0.291796 |
| weak/weak | 42 | -0.118915 | -0.068480 | -0.245867 | -0.433262 | +0.000000 | -0.433262 |
| weak/strong | 184 | -0.063274 | -0.050529 | -0.219157 | -0.332959 | +0.000000 | -0.332959 |
| strong/weak | 9 | -0.082594 | -0.054130 | -0.244248 | -0.380972 | +0.053987 | -0.326985 |
| strong/strong | 187 | -0.053818 | -0.041256 | -0.212819 | -0.307893 | +0.090065 | -0.217827 |
| new | 422 | -0.065033 | -0.048283 | -0.219542 | -0.332858 | +0.176556 | -0.156303 |

### PR9 · 13,344

| Group | N | L | T | K | U | P | R | CW | CU | WC | WU | UC | UW |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| all | 13344 | 13056 | 7088→7088 | 5086→5330 | 6202→6202 | 1943→1699 | 54→54 | 0 | 0 | 244 | 0 | 0 | 0 |
| all/long | 6672 | 6528 | 2294→2294 | 1710→1790 | 4344→4344 | 576→496 | 34→34 | 0 | 0 | 80 | 0 | 0 | 0 |
| all/major | 6528 | 6528 | 3448→3448 | 1815→2059 | 3026→3026 | 1633→1389 | 54→54 | 0 | 0 | 244 | 0 | 0 | 0 |
| all/minor | 6528 | 6528 | 3581→3581 | 3271→3271 | 2947→2947 | 310→310 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| all/short | 6672 | 6528 | 4794→4794 | 3376→3540 | 1858→1858 | 1367→1203 | 20→20 | 0 | 0 | 164 | 0 | 0 | 0 |
| all/tonic-only | 288 | 0 | 59→59 | — | 229→229 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel | 12288 | 12288 | 6610→6610 | 4669→4913 | 5678→5678 | 1941→1697 | 0→0 | 0 | 0 | 244 | 0 | 0 | 0 |
| parallel/long | 6144 | 6144 | 2099→2099 | 1523→1603 | 4045→4045 | 576→496 | 0→0 | 0 | 0 | 80 | 0 | 0 | 0 |
| parallel/major | 6144 | 6144 | 3274→3274 | 1641→1885 | 2870→2870 | 1633→1389 | 0→0 | 0 | 0 | 244 | 0 | 0 | 0 |
| parallel/minor | 6144 | 6144 | 3336→3336 | 3028→3028 | 2808→2808 | 308→308 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel/short | 6144 | 6144 | 4511→4511 | 3146→3310 | 1633→1633 | 1365→1201 | 0→0 | 0 | 0 | 164 | 0 | 0 | 0 |
| relative | 384 | 384 | 306→306 | 306→306 | 24→24 | 0→0 | 54→54 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/long | 192 | 192 | 142→142 | 142→142 | 16→16 | 0→0 | 34→34 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/major | 192 | 192 | 119→119 | 119→119 | 19→19 | 0→0 | 54→54 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/minor | 192 | 192 | 187→187 | 187→187 | 5→5 | 0→0 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/short | 192 | 192 | 164→164 | 164→164 | 8→8 | 0→0 | 20→20 | 0 | 0 | 0 | 0 | 0 | 0 |
| single | 3072 | 3072 | 1614→1614 | 659→669 | 1458→1458 | 955→945 | 0→0 | 0 | 0 | 10 | 0 | 0 | 0 |
| single/b7 | 1536 | 1536 | 834→834 | 401→411 | 702→702 | 433→423 | 0→0 | 0 | 0 | 10 | 0 | 0 | 0 |
| single/broken | 1536 | 1536 | 835→835 | 364→373 | 701→701 | 471→462 | 0→0 | 0 | 0 | 9 | 0 | 0 | 0 |
| single/long | 1536 | 1536 | 514→514 | 170→175 | 1022→1022 | 344→339 | 0→0 | 0 | 0 | 5 | 0 | 0 | 0 |
| single/major | 1536 | 1536 | 828→828 | 98→108 | 708→708 | 730→720 | 0→0 | 0 | 0 | 10 | 0 | 0 | 0 |
| single/minor | 1536 | 1536 | 786→786 | 561→561 | 750→750 | 225→225 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| single/no-b7 | 1536 | 1536 | 780→780 | 258→258 | 756→756 | 522→522 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| single/parallel-01 | 384 | 384 | 315→315 | 120→121 | 69→69 | 195→194 | 0→0 | 0 | 0 | 1 | 0 | 0 | 0 |
| single/parallel-03 | 384 | 384 | 191→191 | 73→73 | 193→193 | 118→118 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| single/parallel-05 | 384 | 384 | 39→39 | 18→18 | 345→345 | 21→21 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| single/parallel-07 | 384 | 384 | 330→330 | 164→167 | 54→54 | 166→163 | 0→0 | 0 | 0 | 3 | 0 | 0 | 0 |
| single/parallel-09 | 384 | 384 | 171→171 | 74→77 | 213→213 | 97→94 | 0→0 | 0 | 0 | 3 | 0 | 0 | 0 |
| single/parallel-11 | 384 | 384 | 185→185 | 75→75 | 199→199 | 110→110 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| single/parallel-13 | 384 | 384 | 11→11 | 7→10 | 373→373 | 4→1 | 0→0 | 0 | 0 | 3 | 0 | 0 | 0 |
| single/parallel-15 | 384 | 384 | 372→372 | 128→128 | 12→12 | 244→244 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| single/short | 1536 | 1536 | 1100→1100 | 489→494 | 436→436 | 611→606 | 0→0 | 0 | 0 | 5 | 0 | 0 | 0 |
| single/together | 1536 | 1536 | 779→779 | 295→296 | 757→757 | 484→483 | 0→0 | 0 | 0 | 1 | 0 | 0 | 0 |
| single/b7/major | 768 | 768 | 422→422 | 0→10 | 346→346 | 422→412 | 0→0 | 0 | 0 | 10 | 0 | 0 | 0 |
| single/no-b7/major | 768 | 768 | 406→406 | 98→98 | 362→362 | 308→308 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |

### PR7 · 14,496

| Group | N | L | T | K | U | P | R | CW | CU | WC | WU | UC | UW |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| all | 14496 | 14400 | 9176→9176 | 7209→7349 | 4956→4956 | 1958→1818 | 49→49 | 0 | 0 | 140 | 0 | 0 | 0 |
| all/long | 7248 | 7200 | 3659→3659 | 2958→3006 | 3366→3366 | 700→652 | 20→20 | 0 | 0 | 48 | 0 | 0 | 0 |
| all/major | 7200 | 7200 | 4430→4430 | 2678→2818 | 2621→2621 | 1752→1612 | 49→49 | 0 | 0 | 140 | 0 | 0 | 0 |
| all/minor | 7200 | 7200 | 4737→4737 | 4531→4531 | 2248→2248 | 206→206 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| all/short | 7248 | 7200 | 5517→5517 | 4251→4343 | 1590→1590 | 1258→1166 | 29→29 | 0 | 0 | 92 | 0 | 0 | 0 |
| all/tonic-only | 96 | 0 | 9→9 | — | 87→87 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel | 13824 | 13824 | 8718→8718 | 6765→6905 | 4791→4791 | 1953→1813 | 0→0 | 0 | 0 | 140 | 0 | 0 | 0 |
| parallel/long | 6912 | 6912 | 3458→3458 | 2758→2806 | 3251→3251 | 700→652 | 0→0 | 0 | 0 | 48 | 0 | 0 | 0 |
| parallel/major | 6912 | 6912 | 4232→4232 | 2480→2620 | 2580→2580 | 1752→1612 | 0→0 | 0 | 0 | 140 | 0 | 0 | 0 |
| parallel/minor | 6912 | 6912 | 4486→4486 | 4285→4285 | 2211→2211 | 201→201 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel/short | 6912 | 6912 | 5260→5260 | 4007→4099 | 1540→1540 | 1253→1161 | 0→0 | 0 | 0 | 92 | 0 | 0 | 0 |
| relative | 384 | 384 | 305→305 | 305→305 | 30→30 | 0→0 | 49→49 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/long | 192 | 192 | 151→151 | 151→151 | 21→21 | 0→0 | 20→20 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/major | 192 | 192 | 120→120 | 120→120 | 23→23 | 0→0 | 49→49 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/minor | 192 | 192 | 185→185 | 185→185 | 7→7 | 0→0 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| relative/short | 192 | 192 | 154→154 | 154→154 | 9→9 | 0→0 | 29→29 | 0 | 0 | 0 | 0 | 0 | 0 |
| single | 4608 | 4608 | 2699→2699 | 1512→1565 | 1700→1700 | 1187→1134 | 0→0 | 0 | 0 | 53 | 0 | 0 | 0 |
| single/long | 2304 | 2304 | 985→985 | 516→544 | 1184→1184 | 469→441 | 0→0 | 0 | 0 | 28 | 0 | 0 | 0 |
| single/major | 2304 | 2304 | 1399→1399 | 377→430 | 847→847 | 1022→969 | 0→0 | 0 | 0 | 53 | 0 | 0 | 0 |
| single/minor | 2304 | 2304 | 1300→1300 | 1135→1135 | 853→853 | 165→165 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| single/short | 2304 | 2304 | 1714→1714 | 996→1021 | 516→516 | 718→693 | 0→0 | 0 | 0 | 25 | 0 | 0 | 0 |

## V1

| Group | N | L | T | K | U | P | R | CW | CU | WC | WU | UC | UW |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| all | 864 | 768 | 790→790 | 768→768 | 74→74 | 0→0 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| all/long | 432 | 384 | 386→386 | 384→384 | 46→46 | 0→0 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| all/short | 432 | 384 | 404→404 | 384→384 | 28→28 | 0→0 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |

## V2

| Group | N | L | T | K | U | P | R | CW | CU | WC | WU | UC | UW |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| all | 1536 | 1152 | 907→907 | 748→748 | 478→478 | 17→17 | 151→151 | 0 | 0 | 0 | 0 | 0 | 0 |
| all/long | 768 | 576 | 415→415 | 338→338 | 270→270 | 7→7 | 83→83 | 0 | 0 | 0 | 0 | 0 | 0 |
| all/short | 768 | 576 | 492→492 | 410→410 | 208→208 | 10→10 | 68→68 | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel | 384 | 384 | 181→181 | 164→164 | 203→203 | 17→17 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel/major | 192 | 192 | 88→88 | 77→77 | 104→104 | 11→11 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel/minor | 192 | 192 | 93→93 | 87→87 | 99→99 | 6→6 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| parallel/short | 192 | 192 | 111→111 | 101→101 | 81→81 | 10→10 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| pedal | 384 | 0 | 142→142 | — | 242→242 | — | — | 0 | 0 | 0 | 0 | 0 | 0 |
| relative | 384 | 384 | 200→200 | 200→200 | 33→33 | 0→0 | 151→151 | 0 | 0 | 0 | 0 | 0 | 0 |
| rival | 384 | 384 | 384→384 | 384→384 | 0→0 | 0→0 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |

## CC0

| Group | N | L | T | K | U | P | R | CW | CU | WC | WU | UC | UW |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| all | 59 | 29 | 51→51 | 24→24 | 3→3 | 0→0 | 2→2 | 0 | 0 | 0 | 0 | 0 | 0 |
| all/long | 39 | 18 | 35→35 | 16→16 | 1→1 | 0→0 | 0→0 | 0 | 0 | 0 | 0 | 0 | 0 |
| all/short | 20 | 11 | 16→16 | 8→8 | 2→2 | 0→0 | 2→2 | 0 | 0 | 0 | 0 | 0 | 0 |
| family/microlag | 11 | 5 | 3→3 | 0→0 | 3→3 | 0→0 | 2→2 | 0 | 0 | 0 | 0 | 0 | 0 |

## CC0 stability · CC0 の安定性

| Semitones | Tracking /59 | Chroma /59 | Seams (baseline, candidate) |
| --- | --- | --- | --- |
| 0 | — | 59 | 258, 258 |
| -2 | 55→55 | 59 | 59, 59 |
| 2 | 56→56 | 59 | 59, 59 |

## 64 IDs · 旧64件の個別結果

| ID | Fixed by | Target | #5 | #7 | #9 | New |
| --- | --- | --- | --- | --- | --- | --- |
| parallel-1/0/Major/long/false | #7 | C major | C minor | C major | C major | C major |
| parallel-1/0/Major/short/true | remaining | C major | C minor | C minor | C minor | C minor |
| parallel-1/1/Major/long/false | #7 | C# major | C# minor | C# major | C# major | C# major |
| parallel-1/1/Major/short/true | #9 | C# major | C# minor | C# minor | C# major | C# major |
| parallel-1/10/Major/short/false | #7 | A# major | A# minor | A# major | A# major | A# major |
| parallel-1/10/Major/short/true | #9 | A# major | A# minor | A# minor | A# major | A# major |
| parallel-1/11/Major/long/false | #7 | B major | B minor | B major | B major | B major |
| parallel-1/2/Major/short/false | #7 | D major | D minor | D major | D major | D major |
| parallel-1/2/Major/short/true | #9 | D major | D minor | D minor | D major | D major |
| parallel-1/3/Major/short/false | #7 | D# major | D# minor | D# major | D# major | D# major |
| parallel-1/3/Major/short/true | #9 | D# major | D# minor | D# minor | D# major | D# major |
| parallel-1/4/Major/long/false | #7 | E major | E minor | E major | E major | E major |
| parallel-1/4/Major/short/false | #7 | E major | E minor | E major | E major | E major |
| parallel-1/4/Major/short/true | #9 | E major | E minor | E minor | E major | E major |
| parallel-1/5/Major/long/false | #7 | F major | F minor | F major | F major | F major |
| parallel-1/6/Major/short/true | #9 | F# major | F# minor | F# minor | F# major | F# major |
| parallel-1/7/Major/short/false | #7 | G major | G minor | G major | G major | G major |
| parallel-1/7/Major/short/true | #9 | G major | G minor | G minor | G major | G major |
| parallel-1/8/Major/short/false | #7 | G# major | G# minor | G# major | G# major | G# major |
| parallel-1/8/Major/short/true | #9 | G# major | G# minor | G# minor | G# major | G# major |
| parallel-1/9/Major/short/true | #9 | A major | A minor | A minor | A major | A major |
| parallel-2/0/Major/short/true | #9 | C major | C minor | C minor | C major | C major |
| parallel-2/1/Major/short/true | #7 | C# major | C# minor | C# major | C# major | C# major |
| parallel-2/10/Major/short/true | #7 | A# major | A# minor | A# major | A# major | A# major |
| parallel-2/11/Major/short/true | #9 | B major | B minor | B minor | B major | B major |
| parallel-2/2/Major/short/true | #9 | D major | D minor | D minor | D major | D major |
| parallel-2/4/Major/long/true | #7 | E major | E minor | E major | E major | E major |
| parallel-2/4/Major/short/true | #9 | E major | E minor | E minor | E major | E major |
| parallel-2/6/Major/long/true | #7 | F# major | F# minor | F# major | F# major | F# major |
| parallel-2/7/Major/long/true | #7 | G major | G minor | G major | G major | G major |
| parallel-2/8/Major/long/true | #7 | G# major | G# minor | G# major | G# major | G# major |
| parallel-2/9/Major/long/true | #7 | A major | A minor | A major | A major | A major |
| parallel-2/9/Major/short/true | #9 | A major | A minor | A minor | A major | A major |
| parallel-3/0/Major/short/false | #9 | C major | C minor | C minor | C major | C major |
| parallel-3/1/Major/long/false | remaining | C# major | C# minor | C# minor | C# minor | C# minor |
| parallel-3/1/Major/short/false | remaining | C# major | C# minor | C# minor | C# minor | C# minor |
| parallel-3/10/Major/short/false | #9 | A# major | A# minor | A# minor | A# major | A# major |
| parallel-3/2/Major/long/false | #9 | D major | D minor | D minor | D major | D major |
| parallel-3/2/Major/short/false | remaining | D major | D minor | D minor | D minor | D minor |
| parallel-3/3/Major/long/false | remaining | D# major | D# minor | D# minor | D# minor | D# minor |
| parallel-3/4/Major/long/false | remaining | E major | E minor | E minor | E minor | E minor |
| parallel-3/4/Major/short/false | remaining | E major | E minor | E minor | E minor | E minor |
| parallel-3/5/Major/long/false | remaining | F major | F minor | F minor | F minor | F minor |
| parallel-3/5/Major/short/false | #9 | F major | F minor | F minor | F major | F major |
| parallel-3/6/Major/short/false | #9 | F# major | F# minor | F# minor | F# major | F# major |
| parallel-3/7/Major/long/false | remaining | G major | G minor | G minor | G minor | G minor |
| parallel-3/8/Major/long/false | remaining | G# major | G# minor | G# minor | G# minor | G# minor |
| parallel-3/9/Major/long/false | remaining | A major | A minor | A minor | A minor | A minor |
| parallel-4/0/Major/short/true | #9 | C major | C minor | C minor | C major | C major |
| parallel-4/1/Major/long/true | #7 | C# major | C# minor | C# major | C# major | C# major |
| parallel-4/10/Major/long/true | #7 | A# major | A# minor | A# major | A# major | A# major |
| parallel-4/10/Major/short/true | #7 | A# major | A# minor | A# major | A# major | A# major |
| parallel-4/11/Major/long/true | #7 | B major | B minor | B major | B major | B major |
| parallel-4/2/Major/long/true | #9 | D major | D minor | D minor | D major | D major |
| parallel-4/2/Major/short/true | #9 | D major | D minor | D minor | D major | D major |
| parallel-4/3/Major/long/true | #7 | D# major | D# minor | D# major | D# major | D# major |
| parallel-4/4/Major/long/true | #7 | E major | E minor | E major | E major | E major |
| parallel-4/6/Major/long/true | #7 | F# major | F# minor | F# major | F# major | F# major |
| parallel-4/6/Major/short/true | #7 | F# major | F# minor | F# major | F# major | F# major |
| parallel-4/7/Major/long/true | #7 | G major | G minor | G major | G major | G major |
| parallel-4/7/Major/short/true | #7 | G major | G minor | G major | G major | G major |
| parallel-4/8/Major/long/true | #7 | G# major | G# minor | G# major | G# major | G# major |
| parallel-4/9/Major/long/true | #7 | A major | A minor | A major | A major | A major |
| parallel-4/9/Major/short/true | #7 | A major | A minor | A major | A major | A major |
