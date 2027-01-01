yad --title "Shutdown" \
    --text "<span font=\"15\">Power Menu</span>\n" \
    --borders "30" \
    --text-align "center" \
    --center \
    --fixed \
    --columns=3 \
    --button "Cancel":1 \
    --button "Quit":2 \
    --button "Restart":3 \
    --button "Lock":4 \
    --button "Sleep":5

case $? in
    1)
        echo canceled
        ;;
    2)
        systemctl poweroff
        ;;
    3)
        reboot
        ;;
    4)
        hyprlock
        ;;
    5)
        systemctl suspend
        ;;
esac
