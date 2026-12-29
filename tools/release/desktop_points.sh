# Where desktop_check.py clicks on each runner's screen. Read a screenshot of the run and correct a point when a screen changed.
case $system-$CHECK in
  *-bots) export STEPS="wait 15; type hello; key enter; wait 40" ;;
  macos-new) export STEPS="click 76,95; wait 3" PROJECT=crates/app/assets/tour/lamp ;;
  *-new) export STEPS="click 25,70; wait 3" PROJECT=crates/app/assets/tour/lamp ;;
esac
