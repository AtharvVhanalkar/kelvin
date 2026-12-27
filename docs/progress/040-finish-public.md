# Public arena comparison, 27 December

Kelvin finished 17 of 20 open boards with no new errors. Freerouting 2.6.0 finished two cleanly. Kelvin had fewer missing connections on 16 boards and tied on four. Both completed Mochi and OpenAirScope without new errors. The other two tied on connections, but Freerouting added three errors on BLDC and 29 on Neo. No router can finish more than every connection.

## Open boards at two cores, 900 seconds

Kelvin used the same `turn` binary as the Thor and VME checks, SHA-256 prefix f66af9a37821. The Freerouting run used Java 25. The input hashes, layers, benchmark options, limits and core counts matched on every row. The second count supplied the gaps. Kelvin added zero errors, broke zero connected pad groups and lost no locked copper or shapes on all 20 boards. The times include the time taken to stop. KiCad can cap individual findings, so the error and warning counts are minimum counts where a cap was reached.

| Board | Layers | Initial gaps | Kelvin gaps | Warnings | Seconds | Freerouting gaps | Errors | Groups broken | Warnings | Seconds | Kelvin copper |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| apple-iie-mmu-3v3 | 4 | 200 | 0 | 0 | 14 | 44 | 0 | 0 | 12 | 904 | cea120d82a |
| argos-demo-board | 4 | 133 | 0 | 1 | 10 | 1 | 0 | 1 | 0 | 34 | 6f24ff1ea2 |
| bldc-motor | 4 | 152 | 0 | 0 | 12 | 0 | 3 | 0 | 0 | 120 | 76af0fdfde |
| echoguard-8 | 4 | 331 | 0 | 0 | 10 | 1 | 1 | 0 | 0 | 103 | 72da197941 |
| falera | 4 | 235 | 0 | 0 | 84 | 2 | 0 | 1 | 0 | 262 | c7d4380cc3 |
| koppar-lte-modem | 4 | 171 | 0 | 0 | 37 | 2 | 0 | 0 | 0 | 59 | da4cae612c |
| maxi030 | 6 | 1413 | 0 | 0 | 303 | 248 | 0 | 0 | 199 | 907 | a3840f212e |
| meshsat-fieldkit | 6 | 900 | 0 | 0 | 394 | 359 | 0 | 3 | 0 | 906 | 08690945c4 |
| mochi | 6 | 673 | 0 | 0 | 41 | 0 | 0 | 0 | 0 | 764 | 84976df5d4 |
| neo-81 | 6 | 400 | 0 | 0 | 524 | 0 | 29 | 0 | 0 | 907 | 6271787e0a |
| ocellus | 6 | 661 | 0 | 0 | 35 | 15 | 0 | 0 | 4 | 907 | 48c2197868 |
| openairscope | 4 | 418 | 0 | 0 | 120 | 0 | 0 | 0 | 0 | 352 | 3a91fa6142 |
| openrx | 6 | 136 | 8 | 0 | 196 | 23 | 0 | 2 | 3 | 905 | d3737b26fc |
| pcb-designs | 4 | 263 | 0 | 0 | 11 | 1 | 0 | 0 | 0 | 105 | 3b832c67cd |
| radian | 6 | 496 | 0 | 0 | 13 | 2 | 0 | 0 | 20 | 906 | d5816e7c62 |
| raidens01 | 4 | 91 | 0 | 0 | 11 | 6 | 0 | 1 | 0 | 905 | b636d29c5b |
| sc14cvmdect-devboa | 4 | 106 | 0 | 0 | 15 | 1 | 0 | 0 | 6 | 216 | d1ba37e652 |
| scan2000 | 4 | 301 | 0 | 0 | 28 | 4 | 0 | 0 | 9 | 233 | 1a20c0a90b |
| sisu-sse-9 | 6 | 396 | 2 | 16 | 696 | 82 | 59 | 3 | 75 | 906 | 152d19facf |
| zynq7035-hardware | 8 | 1243 | 463 | 1 | 918 | 992 | 310 | 4 | 368 | 1416 | 614accbad6 |

The benchmark keeps the OpenRX failure. A separate diagnostic disabling the new choice of which through hole to remove gave zero gaps in 204.61 s on c-1. The inferred cause and the production repair are tracked in [the progress log](040-finish.md).

On c-4, `cd ~/finish && python3 judgeSummary.py free/turn-open.jsonl free/records.jsonl` reports the two runs side by side. The raw projects are in `/dev/shm/free040/turn-open`. Each command runs through the box environment with Kelvin's private KiCad wrapper. The core comparison runs on four cores with 1,200 seconds per board.
