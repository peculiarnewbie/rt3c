#!/usr/bin/env bash
# Writes crates/t3-ui/src/primitives/mod.rs for the primitive list below, plus a placeholder file for
# any primitive that has none yet. Existing primitive files are left alone. Adding a primitive to the
# list is a strong-tier change; cards only fill in their own file.
set -euo pipefail
cd "$(dirname "$0")/../crates/t3-ui/src/primitives"
ids=(badge kbd spinner switch checkbox input textarea tooltip menu dialog select toast empty)
{
	echo '//! One file per primitive, each mirroring `apps/web/src/components/ui/<name>.tsx` upstream.'
	echo '//! Every file exports `pub fn story(p: &Palette) -> El`: its variants side by side, shown by the'
	echo '//! `ui-gallery` scene (`rt3c --snap out.png --scene ui-gallery`). The list below is fixed so'
	echo '//! cards that fill in a primitive never edit this file (regenerate with scripts/stub-primitives.sh).'
	echo
	echo 'mod base;'
	for i in "${ids[@]}"; do echo "pub mod $i;"; done
	echo
	echo 'pub use base::*;'
	echo
	echo 'use crate::Palette;'
	echo 'use rune::El;'
	echo
	echo "/// Every primitive's story, in gallery order."
	echo "pub fn stories() -> Vec<(&'static str, fn(&Palette) -> El)> {"
	echo '    vec!['
	for i in "${ids[@]}"; do echo "        (\"$i\", $i::story),"; done
	echo '    ]'
	echo '}'
} >mod.rs
for i in "${ids[@]}"; do
	[ -e "$i.rs" ] && continue
	cat >"$i.rs" <<EOF
//! Not built yet: card UI-$i in parity/ledger.json.

use crate::Palette;
use rune::{El, text};

pub fn story(p: &Palette) -> El {
    text("$i: not built yet").font(crate::type_scale::XS).color(p.muted_fg)
}
EOF
done
