# Arnav’s speed changes, 30 December

Baseline 06cc38abdb. The optimized CLI is building on kelvin-arnav-a. The API comparison uses copied Jetson, CM5 and api_kitchen_sink boards. Git and MCP follow.

PR 1, partial. Six interleaved optimized runs per case compared ordered protobuf item bytes on three boards at 5, 100, 193, 500 and 1,500 IDs. All matched, including 21 table cells, repeated and missing IDs and a track sharing a footprint ID. Jetson medians at 5, 193 and 1,500 were 104/103, 35,644/29,156 and 259,026/25,166 µs. CM5 at 1,500 was 7,153/2,853 µs. Kept scans through 192 because Jetson regressed at 100. Kept the original flip parent search for duplicate IDs. Left transport alone because the map gain does not depend on it and the new framing adds separate platform and memory risks.
