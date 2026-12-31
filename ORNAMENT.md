# Ornament

An idea, recorded 2026-10-26. Started the same day (David: "a nice
development we want to build on"): the technique in `core`, tried on Ur;
see "Done" at the end.

From the backgammon session (a separate title, which shares no code with
this collection): its board is decorated with braille ornament, and David
asked whether the Ancient Games should have some too. Here, the ornament
would be historical: many of these boards survive as decorated objects.

**The technique.** A braille character (U+2800-U+28FF) is a 2 x 4 grid
of dots in one cell, and in most terminal fonts the dots are close to
square, so fine curves and patterns can be worked out in dot space and
drawn cell by cell. About 50 lines: a function from a dot (x, y) to on or
off, packed into braille characters with one colour per cell. Write it
fresh here; nothing is copied from the backgammon repo.

**Where it goes.**
- The margins around the board, only when the terminal is larger than
  100x30, so the target size stays as it is.
- A band or rim inside the board's frame, where there is room.
- Never over the pieces, the highlights or the numbers.
- An off switch (a key and a `--plain` option): some fonts draw braille
  thin or spaced apart.

**In this collection's style.** Use the amber palette and these frames,
not the backgammon look (brass, walnut, turquoise). Ornament in dim
tones of the game's own colours, so it stays behind the play.

**Sources, as for the rules.** Each pattern names the object or tradition
it follows, in HELP.txt and the rulebook chapter, like the rule sets do.
Where a living tradition is involved (Māori, Hawaiian, Akan), find
published sources and, if possible, people from that tradition, before
drawing anything.

**What was not checked:** everything below is from memory, not read
against sources. Check each object and pattern before using it.

| Game | Ornament idea | Possible source (to check) |
| --- | --- | --- |
| Ur | Rosettes on the five rosette squares; shell and lapis tones; the board's eye and dot patterns | The Royal Game of Ur, British Museum, from the Royal Cemetery at Ur (Woolley) |
| Senet | Lotus or papyrus frieze; checker band; hieroglyphs on the last squares | The senet boxes from Tutankhamun's tomb (Egyptian Museum, Cairo) |
| Mehen | The coiled serpent itself, scale by scale | Surviving Early Dynastic mehen boards |
| Seega | Plain, as Lane describes it played in the sand; a sand texture at most | Lane, *Manners and Customs of the Modern Egyptians* (1836) |
| Tabula | Greek key, guilloche (twisted rope), mosaic borders | Roman floor mosaics; inscribed tabula boards |
| Morris | Guilloche or key border, or carved-stone plainness | Boards cut into Roman steps; the Gokstad ship board |
| Alquerque | Moorish tile stars and interlace; manuscript borders | Alfonso X, *Libro de los juegos* (1283), its illuminations |
| Hnefatafl | Knotwork and animal interlace (Borre, Urnes styles) | The Ballinderry board (National Museum of Ireland); the Gokstad board |
| Fox and Geese | Knotwork, or plain carved wood | European folk boards (needs a better source) |
| Shatranj | Persian arabesques and girih star patterns | Islamic geometric ornament; the shatranj manuscripts (to find) |
| Pachisi | Embroidered cloth: cross-shaped board, floral borders | Cloth pachisi boards; the courtyard board at Fatehpur Sikri |
| Patolli | Aztec step-fret (xicalcoliuhqui); the cross-shaped board | Codex Magliabechiano's patolli scene |
| Mancala | Carved wood; Akan adinkra symbols or kente-like bands, per rule set | Carved boards in museum collections; adinkra references |
| Kōnane | Kapa (bark cloth) patterns; the stone papamū | Hawaiian kapa collections (Bishop Museum); consult |
| Mū tōrere | Kōwhaiwhai rafter patterns; the eight-pointed board | Māori sources; consult before using |

**First steps, if David wants it.**
1. Try it on one game whose object is well documented: Ur (rosettes) or
   Hnefatafl (knotwork).
2. Check how it looks at 100x30 (where it must not appear or crowd) and
   at larger sizes, by painting frames to images.
3. Make sure the rulebook capture (`core/src/capture.rs`, SVG) draws
   braille properly.
4. Only then decide whether every game gets it.

## Done (2026-10-26)

- `core/src/ornament.rs`: `paint` (one colour) and `paint_in` (a colour
  per dot, a cell takes its majority colour) draw a dot pattern over an
  area on blank cells only, so ornament drawn last can never cover a
  piece, highlight or number; `dim` mixes a colour toward the background;
  `rosette` gives the petal of a dot. `--plain` and the O key (handled in
  `shell::run`, so every game has it) turn it off.
- `core/src/capture.rs`: braille drawn as round dots, evenly spaced, so
  the rulebook pictures do not depend on a font; `--size WxH` draws a
  picture at another size (with `--rulebook-screen`), to see larger
  terminals.
- Ur (`ur/src/ui.rs`, `draw_rim`, `draw_margins`): checked against the
  British Museum's record for 120834 (via Wayback; the live page blocks
  scripts) and a CC0 photograph on Commons, both in
  `~/references/ancient-games/ornament/ur/`. The rim carries a row of shell
  lozenges (the top's border); beyond 100x30, if the margins have room
  (about 140 columns and up), the rosettes in outline, eight petals red and
  blue in turn. The eye plaques and red and shell strips of the box's
  sides are not used yet. Chapter 01 has "The ornament", with the sources.
- Looked at as images (typst renders the SVG to PNG; snap's typst cannot
  read /tmp, so render under `target/`): 100x30, 120x34 (margins too narrow,
  no rosettes), 140x40, 180x50. Not yet seen in a real terminal font.
- Found on the way: Ur's layout put the key line one row below the screen
  at some heights (120x34); fixed.

David looked at Ur in his terminal (2026-10-26: "Lovely"), then asked
for the other games.

## The other games (2026-10-26)

Researched by four subagents from museum records and photographs (notes,
images and BibTeX in `~/references/ancient-games/ornament/<game>/`),
each picture looked at again before drawing. Each chapter has "The
ornament" with its sources; each F1 help names it under the keys.
Shared helpers in `core/src/ornament.rs`: `rim`, `band`, `stack`,
`beside`, `edge`, `roomy`.

| Game | Where | What, after |
| --- | --- | --- |
| Senet | rim; margins (about 170 columns) | the drawer's checker and the ankh and djed panels of the faience box of Amenhotep III, Brooklyn 49.56a-b |
| Mehen | rim | the cross-hatched scales of the tail, alabaster board, Chicago ISAC E16950 |
| Hnefatafl | rim (not the lettered bottom); margins | Ballinderry's chevrons between pellets (NMI 1932:6533); Gokstad's X knot (Nicolaysen 1882) |
| Fox & Geese | the four corners beside the cross, any size | the ivory lozenges of the Granada games box, V&A 154-1900 |
| Morris | rim; margins | the ebony bars of the same box's merelles ring; Gokstad's four-lobed knot. Morabaraba plain |
| Shatranj | a hem round the cloth, only beyond 100x30 | the triangle band of a terracotta shah, Met 1975.317 |
| Tabula | margins | half, whole and half compass rosette of the Photius board, Aphrodisias (InsAph 69). No rim: real rims are plain |
| Alquerque | rim; margins | the inlaid edge and the castle quatrefoil of Alfonso X's alquerque pictures. Fanorona plain |
| Pachisi | the four corners beside the cross, beyond 100x30 | the flower of Ambav's painting of Sovan Singh, Met 2019.123 |
| Patolli | the mat's four quarters, any size; above the mat, beyond 100x30 | the mat weave and the five discs of the Codex Magliabechiano, fol. 60r |

Left plain: Seega (sand, Lane), Mancala, Kōnane, Mū tōrere (living
traditions: sources and people first, David's call), Morabaraba and
Fanorona (living games).

Choices made on the way: no hexagram (Shatranj's Libro folio, Alquerque's
hare board) and no Gokstad fret (it reads as a swastika); no step-fret for
Patolli (in no patolli picture); Senet's signs in standard form, not the
box's freehand; the lion of León too small to draw. Fixed on the way: the
key line below the screen at some heights in Senet too.

Patolli after David's look (2026-10-26): the board was a fixed size,
tiny on a large terminal, and the discs far off in the margins. The
compartments now grow with the terminal (`cell_size`, 3 by 1 at 100x30,
unchanged there), ruled apart by the mat when larger; the discs stand in
a row above the mat, as in the codex. David then asked to check all of
them: at his 190x58 eleven boards stopped growing early (fixed sizes or
low caps). All now grow (Ur, Senet, Mancala, Mū tōrere, Pachisi, Tabula,
Seega, Kōnane, Fox & Geese, Shatranj, Alquerque), with pieces, pits and
marks growing too; every rulebook picture at 100x30 is byte-identical.
Round stones on large boards use `draw::disc` (edges in half blocks).

## Materials and pieces (0.7.0, 2026-12-31)

`core/src/look.rs` draws every board and piece in half-block pixels: wood,
stone, lava, glaze, cloth and sand with a lit edge and a shadow. This is
rendering, not ornament: it adds no pattern and no claim about an object,
so the games left plain above (Seega, Mancala, Kōnane, Mū tōrere,
Morabaraba, Fanorona) have it too, and nothing else. The ornament is
unchanged: its functions, places and colors are those of 0.6.0, on cells
that `look` leaves blank for it (`Pix::flat`, and the outer ring of
`Pix::board`). `--plain` and O still turn off the ornament alone.

One shape follows a source: Senet's cones and spools (Bell 1969, p. 26, as
the Senet chapter already says). The fox's face, the king's cross and the
seeds, shells and beans are our own simple drawings.

**Next:** David to look at them in a terminal.
