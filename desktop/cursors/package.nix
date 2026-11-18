{ pkgs }:
# Two XCursor themes. Each draws the arrow and the text I-beam for its
# experience and links every other shape from a complete base theme.
#
# The themes are self-contained on purpose. The pinned Hyprland loads a theme
# and the themes it inherits in alphabetical order of their directory paths
# and keeps the first copy of each shape, so an inherited base would replace
# these drawings.
pkgs.runCommand "kirios-cursors"
  {
    nativeBuildInputs = [
      pkgs.librsvg
      pkgs.xcursorgen
    ];
    meta = {
      description = "KiriOS pointer themes for the Quiet and Studio experiences";
      platforms = pkgs.lib.platforms.linux;
    };
  }
  ''
    build() {
      theme=$1
      slug=$2
      base="${pkgs.bibata-cursors}/share/icons/$3/cursors"
      dir="$out/share/icons/$theme/cursors"
      mkdir -p "$dir" work
      for shape in arrow text; do
        : > "work/$shape.cfg"
        for size in 24 32 48 64; do
          rsvg-convert -w "$size" -h "$size" "${./.}/$slug-$shape.svg" -o "work/$shape-$size.png"
          if [ "$shape" = arrow ]; then
            hot_x=$((size * 5 / 32))
            hot_y=$((size * 3 / 32))
          else
            hot_x=$((size / 2))
            hot_y=$((size / 2))
          fi
          echo "$size $hot_x $hot_y work/$shape-$size.png" >> "work/$shape.cfg"
        done
      done
      xcursorgen work/arrow.cfg "$dir/left_ptr"
      xcursorgen work/text.cfg "$dir/xterm"
      # Every name the base theme resolves to its arrow or I-beam points at
      # the drawings above; every other shape links to the base theme's file.
      base_arrow=$(basename "$(readlink -f "$base/left_ptr")")
      base_text=$(basename "$(readlink -f "$base/xterm")")
      for entry in "$base"/*; do
        name=$(basename "$entry")
        target=$(basename "$(readlink -f "$entry")")
        [ -e "$dir/$name" ] && continue
        if [ "$target" = "$base_arrow" ]; then
          ln -s left_ptr "$dir/$name"
        elif [ "$target" = "$base_text" ]; then
          ln -s xterm "$dir/$name"
        else
          ln -s "$entry" "$dir/$name"
        fi
      done
      for alias in default arrow; do
        [ -e "$dir/$alias" ] || ln -s left_ptr "$dir/$alias"
      done
      [ -e "$dir/text" ] || ln -s xterm "$dir/text"
      printf '[Icon Theme]\nName=%s\nComment=KiriOS pointer for the %s experience\n' \
        "$theme" "$slug" > "$out/share/icons/$theme/index.theme"
      rm -r work
    }
    build Kiri-Quiet quiet Bibata-Modern-Classic
    build Kiri-Studio studio Bibata-Modern-Ice
  ''
