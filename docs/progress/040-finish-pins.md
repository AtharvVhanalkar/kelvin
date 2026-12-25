# Chip pin swaps

The command is `pin.swap_functions`. The palette takes the chip reference and two pin numbers. In AX or `kelvin do`, use `return kelvin.apply("pin.swap_functions", {reference:"U1", first:"A2", second:"B3"}).output[0]`.

The command requires a single placed unit, one linked footprint, one pad per pin and two different nets. It checks both selected functions against the destination library pins. It swaps the schematic pin positions and active functions, then compares the exported netlist before changing the board. Both changes belong to one engine commit.

The scratch project in `~/pins040` on kelvin-c-4 embeds KiCad’s stock MCU_ST_STM32C0 STM32C011D6Yx symbol. A2 and B3 both list TIM3_CH2 and USART1_TX. The two-pad board is a fixture. KiCad exports TIM3_CH2_A2 and USART1_TX_B3. The first build refused that valid pair because it compared the full exported string with the bare function. The revised command verifies the physical pin suffix separately.

## Evidence on kelvin-c-4

- The app and CLI built. The first relink ran out of space. Removing this run’s engine incremental cache freed 2 GB and the relink passed. The box is paused and has little free disk.
- The CLI saved both files in `~/pins040/checked`. KiCad exported SIG1 with TIM3_CH2 on A2 before and B3 after, and SIG2 with USART1_TX on B3 before and A2 after. The board recorded the same functions. KiCad reported 0 DRC errors and 0 unconnected items both times. ERC reported 12 errors both times on the partial fixture. Kelvin reported none new.
- MCP applied one edit. One undo reported U1’s footprint and symbol changed back. The queried netlist returned to TIM3_CH2_A2 and USART1_TX_B3.
- Four refused CLI saves left SHA-256 sums unchanged. B3 cannot take PB6 even though both pins are bidirectional. A locked footprint, an attached segment and a locked attached segment each blocked the swap.
- Inspected `/tmp/pins040-proof.png` and `/tmp/pins040-denied.png` from the app. A temporary box-only scene filled the palette form. Both firmware moves were visible before Apply. The refused form named B3 and PB6 and disabled Apply. No mouse or keyboard replay, full production board, filled-zone fixture or whole-corpus run.
