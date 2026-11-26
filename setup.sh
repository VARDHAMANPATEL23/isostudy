#!/usr/bin/env bash
# ==============================================================================
# setup.sh — isostudy developer environment & skills setup
#
# Usage:
#   ./setup.sh              Full setup (doctor check, skills clone, cargo build)
#   ./setup.sh --skills     Clone or update upstream developer skills only
#   ./setup.sh --doctor     Verify prerequisites without building
# ==============================================================================

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
cd "$ROOT"

# Terminal styling
if [[ -t 1 && -z "${NO_COLOR:-}" ]]; then
  B=$'\e[1m' D=$'\e[2m' R=$'\e[0m'
  RED=$'\e[38;5;203m' GRN=$'\e[38;5;120m' YEL=$'\e[38;5;221m'
  BLU=$'\e[38;5;75m'  CYN=$'\e[38;5;81m'   DIM=$'\e[38;5;242m'
else
  B="" D="" R="" RED="" GRN="" YEL="" BLU="" CYN="" DIM=""
fi

ok()   { printf "  %s✓%s %s\n" "$GRN" "$R" "$*"; }
warn() { printf "  %s!%s %s\n" "$YEL" "$R" "$*"; }
bad()  { printf "  %s✗%s %s\n" "$RED" "$R" "$*"; }
info() { printf "  %s›%s %s\n" "$CYN" "$R" "$*"; }
hint() { printf "    %s%s%s\n" "$DIM" "$*" "$R"; }

draw_box_header() {
  local title="$1" sub="${2:-}"
  local term_w; term_w=$(tput cols 2>/dev/null || echo 80)
  (( term_w > 90 )) && term_w=90

  local len1=${#title}
  local len2=${#sub}
  local inner_w=$len1
  (( len2 > inner_w )) && inner_w=$len2
  (( inner_w < 66 )) && inner_w=66

  local max_inner=$((term_w - 8))
  (( max_inner < 40 )) && max_inner=40
  if (( inner_w > max_inner )); then
    inner_w=$max_inner
  fi

  if (( ${#title} > inner_w )); then
    title="${title:0:$((inner_w - 3))}..."
  fi
  if (( ${#sub} > inner_w )); then
    sub="...${sub:$((${#sub} - inner_w + 3))}"
  fi

  local line_h="" i
  for ((i = 0; i < inner_w + 2; i++)); do line_h+="─"; done

  # Top border
  printf "  %s╭%s╮%s\n" "$CYN" "$line_h" "$R"

  # Line 1: Title
  local pad1=$((inner_w - ${#title}))
  local sp1=""
  for ((i = 0; i < pad1; i++)); do sp1+=" "; done
  printf "  %s│%s %s%s%s%s %s│%s\n" "$CYN" "$R" "$B$CYN" "$title" "$R" "$sp1" "$CYN" "$R"

  # Line 2: Subtitle
  if [[ -n "$sub" ]]; then
    local pad2=$((inner_w - ${#sub}))
    local sp2=""
    for ((i = 0; i < pad2; i++)); do sp2+=" "; done
    printf "  %s│%s %s%s%s%s %s│%s\n" "$CYN" "$R" "$DIM" "$sub" "$R" "$sp2" "$CYN" "$R"
  fi

  # Bottom border
  printf "  %s╰%s╯%s\n" "$CYN" "$line_h" "$R"
}

banner() {
  echo
  draw_box_header "◆ isostudy Development Environment Setup" "Prerequisites, Upstream Skills & Workspace Compilation"
  echo
}

check_prereqs() {
  info "Checking system prerequisites..."
  local errors=0

  # 1. Rust & Cargo
  if command -v cargo >/dev/null && command -v rustc >/dev/null; then
    ok "Rust $(rustc --version | awk '{print $2}') & Cargo installed."
  else
    bad "Rust / Cargo is missing."
    hint "Install via: curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh"
    errors=$((errors + 1))
  fi

  # 2. Linux GUI libraries
  if [[ $(uname) == "Linux" ]]; then
    local missing_libs=()
    for lib in xkbcommon wayland-client; do
      if command -v pkg-config >/dev/null; then
        pkg-config --exists "$lib" || missing_libs+=("$lib")
      else
        ls /usr/lib*/lib"$lib".so /usr/lib/*/lib"$lib".so >/dev/null 2>&1 || missing_libs+=("$lib")
      fi
    done
    if (( ${#missing_libs[@]} == 0 )); then
      ok "GUI libraries (libxkbcommon, libwayland-client) present."
    else
      bad "Missing Linux GUI development libraries: ${missing_libs[*]}"
      hint "Ubuntu/Debian: sudo apt install libxkbcommon-dev libwayland-dev"
      hint "Fedora:        sudo dnf install libxkbcommon-devel wayland-devel"
      errors=$((errors + 1))
    fi
  fi

  # 3. Python 3
  if command -v python3 >/dev/null; then
    ok "Python $(python3 --version | awk '{print $2}') installed."
  else
    warn "Python 3 is recommended for tools/isokit.py and diagram generation."
  fi

  # 4. Git
  if command -v git >/dev/null; then
    ok "Git installed."
  else
    bad "Git is required to fetch upstream developer skills."
    errors=$((errors + 1))
  fi

  # 5. Node.js (Optional, for Anatomy skill JS audits)
  if command -v node >/dev/null; then
    ok "Node.js $(node --version) installed (for skills audit/rendering)."
  else
    hint "(Optional) Node.js 20+ is recommended if modifying Anatomy figures directly."
  fi

  return $errors
}

setup_skills() {
  info "Configuring upstream agent skills from developer repositories..."
  mkdir -p .agents/skills

  # 1. Anatomy Skill (by @wheresryan22)
  # Repository: https://github.com/wheresryan22/anatomy
  if [[ -d ".agents/skills/anatomy/.git" ]]; then
    ok "Anatomy skill present. Updating from origin/main..."
    git -C .agents/skills/anatomy pull --ff-only 2>/dev/null || warn "Could not pull latest Anatomy skill (offline or dirty working copy)."
  elif [[ -d ".agents/skills/anatomy" ]]; then
    ok "Anatomy skill directory present (.agents/skills/anatomy)."
  else
    info "Cloning Anatomy skill from https://github.com/wheresryan22/anatomy.git..."
    if git clone --depth 1 https://github.com/wheresryan22/anatomy.git .agents/skills/anatomy 2>/dev/null; then
      ok "Cloned Anatomy skill (MIT © Ryan)."
    else
      warn "Failed to clone Anatomy skill. You can clone it manually or run: npx skills add wheresryan22/anatomy"
    fi
  fi

  # 2. Hairline Skill (by @lucasmarkes)
  # Repository: https://github.com/lucasmarkes/hairline
  if [[ -d ".agents/skills/hairline/.git" ]]; then
    ok "Hairline repository present. Updating from origin/main..."
    git -C .agents/skills/hairline pull --ff-only 2>/dev/null || warn "Could not pull latest Hairline (offline or dirty working copy)."
  elif [[ -d ".agents/skills/hairline" || -d ".agents/skills/hairline-create" ]]; then
    ok "Hairline skill present (.agents/skills/hairline)."
  else
    info "Cloning Hairline engine from https://github.com/lucasmarkes/hairline.git..."
    if git clone --depth 1 https://github.com/lucasmarkes/hairline.git .agents/skills/hairline 2>/dev/null; then
      ok "Cloned Hairline engine (MIT © Lucas Markes)."
    else
      warn "Failed to clone Hairline. You can clone it manually: git clone https://github.com/lucasmarkes/hairline.git .agents/skills/hairline"
    fi
  fi
}

build_and_verify() {
  info "Compiling Rust workspace crates..."
  cargo build --workspace

  info "Running test suite..."
  cargo test --workspace --no-default-features

  info "Validating demo subject schema & figures..."
  cargo run -q --no-default-features -- --workspace examples validate demo-subject
  ok "Demo subject validated with 0 errors."
}

# ------------------------------------------------------------------------------
# Entry Point
# ------------------------------------------------------------------------------
banner

case "${1:-}" in
  --skills|skills)
    setup_skills
    printf "\n  %s✓ Skills setup complete.%s\n\n" "$GRN" "$R"
    exit 0
    ;;
  --doctor|doctor|--check)
    check_prereqs
    printf "\n  %s✓ Doctor check completed.%s\n\n" "$GRN" "$R"
    exit 0
    ;;
  "")
    check_prereqs
    echo
    setup_skills
    echo
    build_and_verify
    printf "\n  %s✓ Setup finished successfully! Run ./isostudy.sh to start.%s\n\n" "$GRN" "$R"
    ;;
  *)
    printf "Usage: %s [--skills | --doctor]\n" "$0"
    exit 1
    ;;
esac
