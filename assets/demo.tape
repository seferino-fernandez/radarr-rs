# Demo GIF for the README.
#
# Regenerate with `vhs assets/demo.tape` from the repository root, against a
# throwaway Radarr with a /movies root folder and a few movies already added,
# and with RADARR_BASE_URL and RADARR_API_KEY exported in the calling shell.
# The tape adds The Matrix, so run it against a library that does not have it
# yet.

Output assets/demo.gif

Require radarr
Require jq

Set Shell "bash"
Set FontSize 16
Set Width 1280
Set Height 560
Set Padding 24
Set TypingSpeed 40ms
Set Theme "Catppuccin Mocha"

Hide
Type "export PS1='$ ' && clear"
Enter
Show

Type "radarr status | head -9"
Sleep 500ms
Enter
Sleep 3s

Type "clear && radarr movies lookup 'the matrix' | head -9"
Sleep 500ms
Enter
Sleep 4s

Type "clear && radarr movies create --tmdb-id 603 --quality-profile-id 4 --root-folder-path /movies --monitored | head -21"
Sleep 500ms
Enter
Sleep 4s

Type "clear && radarr movies list"
Sleep 500ms
Enter
Sleep 4s

Type `clear && radarr -o json movies list | jq -r '.items[] | [.year, .title] | @tsv'`
Sleep 500ms
Enter
Sleep 5s
