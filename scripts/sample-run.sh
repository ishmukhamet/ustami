#!/usr/bin/env sh
set -eu

USTAMI_STATE_DIR=.ustami-state USTAMI_DRY_RUN=1 \
  cargo run --quiet -- run \
  --profile coding \
  --text 'ну короче попроси кодекс посмотреть почему падает терраформ план в гитхаб экшенс' \
  --copy
