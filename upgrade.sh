#!/bin/bash
set -euo pipefail

# Upgrade an install to a release without a git checkout. deploy.sh installs
# this as vinoauthface-upgrade, and vinoauthface-update links to it. Every
# upgrade is a full reinstall, done by the deploy logic the release shipped
# with, so config, templates and PAM are kept the same way a re-run of
# deploy.sh keeps them.
#
# It hands over to install.sh, which installs the release's binaries, CPU or
# NPU (OpenVINO) alike: nothing builds. Run as root alone (the tray's helper),
# an NPU install keeps the OpenVINO runtime it has, since there is no user to
# run ovfetch as.
#
#   sudo vinoauthface-upgrade          # the newest release
#   sudo vinoauthface-upgrade v3       # a specific one (also to go back)
#   sudo vinoauthface-upgrade --force  # reinstall even if already on it
#   sudo vinoauthface-upgrade --no-gui # drop the tray and settings window
#   sudo vinoauthface-upgrade --gui    # add them
#   sudo vinoauthface-upgrade --uninstall [--purge]  # run the installed uninstaller

if [ -t 1 ] && [ -z "${NO_COLOR:-}" ]; then
    BOLD=$'\e[1m' GREEN=$'\e[32m' RED=$'\e[31m' RESET=$'\e[0m'
else
    BOLD="" GREEN="" RED="" RESET=""
fi
ok()   { printf '  %s✓%s %-10s %s\n' "$GREEN" "$RESET" "$1" "$2"; }
fail() {
    printf '%s✗ %s%s\n' "$RED" "$1" "$RESET" >&2
    shift
    local line
    for line in "$@"; do printf '  %s\n' "$line" >&2; done
}

USAGE="Usage: sudo vinoauthface-upgrade [vN] [--force] [--gui|--no-gui] | --uninstall [--purge]"
# Where deploy.sh puts it. Fixed, so root never runs one found some other way.
UNINSTALLER="/usr/local/share/face-auth/uninstall.sh"
usage() {
    cat <<EOF
$USAGE

  vN           that release instead of the newest (also to go back)
  --force      reinstall even if already on it
  --gui        add the tray icon and settings window
  --no-gui     remove them
  --uninstall  remove vinoAuthFace, keeping face templates
  --purge      with --uninstall: remove face templates too
  -h, --help   show this and exit
EOF
}
TAG=""
GUI=""
FORCE=0
UNINSTALL=0
PURGE=0
for arg in "$@"; do
    case "$arg" in
        -h|--help) usage; exit 0 ;;
        --uninstall) UNINSTALL=1 ;;
        --purge) PURGE=1 ;;
        --force) FORCE=1 ;;
        # Changes what is installed, so it runs on the current release too.
        --gui|--no-gui) GUI="$arg"; FORCE=1 ;;
        v[0-9]*) TAG="$arg" ;;
        *) fail "Unknown option '$arg'" "$USAGE"; exit 1 ;;
    esac
done
if [ -n "$TAG" ] && ! [[ "$TAG" =~ ^v[0-9]+(\.[0-9]+)*$ ]]; then
    fail "Not a release tag: '$TAG'" "$USAGE"
    exit 1
fi

if [ "$UNINSTALL" = 1 ]; then
    for arg in "$@"; do
        case "$arg" in
            --uninstall|--purge) ;;
            *) fail "--uninstall takes only --purge, not '$arg'" "$USAGE"; exit 1 ;;
        esac
    done
elif [ "$PURGE" = 1 ]; then
    fail "--purge only goes with --uninstall" "$USAGE"
    exit 1
fi

if [ "$(id -u)" -ne 0 ]; then
    fail "Run this with sudo" "It installs into, or removes from, /usr/local, /etc and /var/lib."
    exit 1
fi

if [ "$UNINSTALL" = 1 ]; then
    if [ ! -f "$UNINSTALLER" ]; then
        fail "vinoAuthFace isn't installed" "There is no $UNINSTALLER."
        exit 1
    fi
    UNINSTALL_ARGS=()
    [ "$PURGE" = 1 ] && UNINSTALL_ARGS+=(--purge)
    exec bash "$UNINSTALLER" "${UNINSTALL_ARGS[@]}"
fi

# Keep in step with deploy.sh.
RELEASE_REPO="karanshukla/vinoAuthFace"

printf '%svinoAuthFace upgrade%s\n' "$BOLD" "$RESET"

INSTALLED="$(/usr/local/bin/vinoauthface --version 2>/dev/null | awk '{ print $2 }' || true)"

if [ -z "$TAG" ]; then
    if [ -n "${FACE_AUTH_DEPLOY_RELEASE_BASE:-}" ]; then
        fail "Name the release to install" "FACE_AUTH_DEPLOY_RELEASE_BASE is set, so the latest can't be looked up."
        exit 1
    fi
    # Not releases/latest, for the same reason as deploy.sh: it skips
    # pre-releases.
    TAG="$(curl -fsSL "https://api.github.com/repos/$RELEASE_REPO/releases?per_page=1" \
        | grep -o '"tag_name": *"[^"]*"' | head -1 | cut -d'"' -f4 || true)"
    if [ -z "$TAG" ]; then
        fail "Could not find the latest release of $RELEASE_REPO"
        exit 1
    fi
fi

if [ "$INSTALLED" = "$TAG" ] && [ "$FORCE" = 0 ]; then
    ok Version "$TAG is already installed (--force to reinstall it)"
    exit 0
fi
ok Version "${INSTALLED:-nothing} installed, installing $TAG"

# A --no-tray install stays one.
DEPLOY_ARGS=()
if [ -n "$GUI" ]; then
    DEPLOY_ARGS+=("$GUI")
elif [ ! -x /usr/local/bin/vinoauthface-tray ]; then
    DEPLOY_ARGS+=(--no-tray)
fi

printf '\n'
bash /usr/local/share/face-auth/install.sh "$TAG" "${DEPLOY_ARGS[@]}"

# Upgrades of NPU installs used to build here, into the user's cache. Nothing
# reads it any more. As the user: it's in their home, so root resolving the
# path could be steered elsewhere by a symlinked ~/.cache.
if [ -n "${SUDO_USER:-}" ]; then
    user_home="$(getent passwd "$SUDO_USER" | cut -d: -f6)"
    if [ -n "$user_home" ] && [ -d "$user_home/.cache/vinoauthface" ]; then
        sudo -u "$SUDO_USER" rm -rf "$user_home/.cache/vinoauthface"
    fi
fi
