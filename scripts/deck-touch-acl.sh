#!/usr/bin/env bash
# One-time grant so a non-root user can read the Steam Deck's touchscreen from evdev
# (multitouch in fm1-live). The deck user already has an ACL on /dev/input/js0 (gamepad);
# this does the same for the touch node /dev/input/event*.
#
#   sudo scripts/deck-touch-acl.sh            # guess the node
#   sudo scripts/deck-touch-acl.sh event7    # explicit node name
#
# Afterwards the user must re-login (or the app just works for the rest of this boot,
# since ACLs apply to the kernel object, not the login session).
set -euo pipefail

if [[ $EUID -ne 0 ]]; then
  echo "run with sudo: sudo $0 [eventN]" >&2
  exit 1
fi

node="${1:-}"

# find the direct-touch multitouch node: INPUT_PROP_DIRECT + ABS_MT_POSITION_X
if [[ -z $node ]]; then
  for d in /sys/class/input/event*/device; do
    props=$(cat "$d/properties" 2>/dev/null || echo 0)
    caps=$(cat "$d/capabilities/abs" 2>/dev/null || echo 0)
    # properties bit 1 = INPUT_PROP_DIRECT; abs bit 53 = ABS_MT_POSITION_X
    p=$(( props ))
    c=$(( caps ))
    if [[ $(( p & 2 )) -eq 2 && $(( c & (1 << 53) )) -eq $(( 1 << 53 )) ]]; then
      name=$(basename "$(dirname "$d")")
      node="/dev/input/$name"
      break
    fi
  done
  if [[ -z $node ]]; then
    echo "could not find a direct-touch multitouch node; pass it explicitly" >&2
    exit 2
  fi
  echo "found direct-touch node: $node"
fi

# node may be just a name (event7)
[[ $node == event* ]] && node="/dev/input/$node"

if [[ ! -e $node ]]; then
  echo "$node does not exist on this machine" >&2
  exit 3
fi

user="${SUDO_USER:-}"
if [[ -z $user ]]; then
  echo "no SUDO_USER; pass the user: sudo -u deck ... or set SUDO_USER" >&2
  exit 4
fi

setfacl -m "u:$user:rw" "$node"
# make it survive reboots: udev rule that re-applies the ACL
cat > /etc/udev/rules.d/99-fm1-touch.rules <<EOF
# fm1-live multitouch: let $user read $node
KERNEL=="$(basename "$node")", SUBSYSTEM=="input", RUN+="/usr/bin/setfacl -m u:$user:rw /dev/input/$(basename "$node")"
EOF
systemctl daemon-reload 2>/dev/null || true
echo
echo "granted rw on $node to $user, and wrote /etc/udev/rules.d/99-fm1-touch.rules"
echo "log out/in (or just re-run fm1-live — ACLs apply to the node object) and it works."
