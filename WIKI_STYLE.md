# Command page style

How scripting command pages on the BI community wiki should be written so that
they parse into `dist/commands`. Each rule below is the majority pattern
across the command pages, which is also what the parser handles best. Counts
are from a snapshot of all 2700 command pages (December 2026).

When a page breaks one of these rules, queue an edit that brings it in line
(see [Editing the wiki](README.md#editing-the-wiki)) rather than teaching the
parser a one-off format.

## Syntax lines

```text
|s1= unit [[doArtilleryFire]] [position, type, rounds]
|s2since= arma3 2.22
```

- Arguments go either side of the command link, using the parameter names
  from the `p` lines.
- An array argument is written out as `[a, b, c]`. Use `...` for repetition:
  `[item1, item2, ...]`, `[name1, value1, name2, value2, ...]`.
- Only the call goes on the line: no `<br>`, icons or `{{Feature}}` boxes.
  Version and effect go in `sNsince=` and `sNeffect=` lines.
- Don't write alternatives into the syntax line (`id or sound`). Use one
  parameter whose type lists the alternatives (see below), or a second syntax.
- If a page shares another command's syntax, write `|s1= see [[otherCommand]]`
  (as on `remoteExecCall`). The parser copies the syntax from that page.

## Parameter and return lines

```text
|p1= name: [[Type]] - description
|p2= name: [[Type]] - (Optional, default value) description
|r1= [[Type]] - description
```

- `name: [[Type]]` (5403 of 5569 `p` lines). The name is plain text, exactly as
  it appears in the syntax line: no links, no `(Optional)`, no bold needed.
- The type comes straight after `name:`, with no `-` in front of it.
- The description follows ` - `.
- Every `p` line's name must be in the syntax line. One that isn't is left out
  of the output, and the page is reported as partial.
- When a `[[Number]]` is followed by a list of its values, every bullet is a
  whole number (`* 0 - description`); otherwise it is read as any number.
- Optional parameters: `- (Optional, default value) description` (343), or
  `- (Optional) description` when there is no default (81).
- Return lines start with the type (3139 of 3154). Give each syntax its own
  `rN` line, even if it is `[[Nothing]]`; don't write "same as above".
- No placeholder `p` lines left empty from the page template.

## Types

Every type is a link to a data type page:

| Write | Means |
| --- | --- |
| `[[Number]]`, `[[String]]`, `[[Object]]`, ... | that type |
| `[[Position#PositionAGL\|PositionAGL]]` | a position format |
| `[[Number]] in range 0..1` | a number range |
| `[[Object]] or [[Group]]` | either type |
| `[[Object]], [[Group]] or [[Side]]` | any of these |
| `[[Array]] of [[Object]]s` | an array of objects |
| `[[Array]] of [[Object]]s or [[Group]]s` | an array whose items are objects or groups |
| `[[Object]] or [[Array]] of [[Object]]s` | an object, or an array of objects |
| `[[Array]] of [[String]]s or [[Array]] of [[Number]]s` | either kind of array |
| `[[Array]] format [[Position#PositionAGL\|PositionAGL]]` | that array type |
| `[[Number]] or {{GVI\|arma3\|2.10\|size= 0.75}} [[String]]` | String accepted since 2.10 |

- Use a real data type. Not `Number` without the link, not `[[Unknown]]`, not
  a link to a command used as a type (except `[[netId]]`, read as a String).
- Don't put the type inside a `{{Feature}}` box. A table can go in the
  description.
- The one type table the parser reads is the "Introduced in" / "Possible Type"
  table on the comparison operators (`a == b`, `a != b`). Leave those tables
  as they are, along with `b: identical to ''a''<nowiki/>'s type`. Don't use
  that table on new pages; use a type list.
- A bare `[[Array]]` parses as "array of anything". Prefer saying what is in
  it: `[[Array]] of [[String]]s`, or an array format (below).
  `arma3-wiki-parse failures --loose` lists pages with vague types.

## Arrays with a fixed format

Name the elements in the type, then document each one on its own bullet line
using the same names (`[[Array]] with [...]` appears 134 times, element
bullets 804 times):

```text
|r1= [[Array]] with [screenW, screenH, aspectRatio]
* screenW: [[Number]] - width of the screen in pixels
* screenH: [[Number]] - height of the screen in pixels
* {{GVI|arma3|1.94|size= 0.75}} aspectRatio: [[Number]] - screen aspect ratio
```

- Every name in `[...]` needs a bullet with the same spelling (and case), and
  every bullet's name must be in `[...]`.
- An index before the name is fine: `* 0 - isMan: [[Boolean]] - ...`.
- Arrays of such arrays: `[[Array]] of [[Array]]s with [a, b]`.
- Nested arrays: give the element `[[Array]] with [c, d]` and document its
  elements with `**` bullets.
- Notes about the elements go after the list, as prose or in a `{{Feature}}`
  box. Bullets inside a `{{Feature}}` box are not read as elements.

## Alternatives with their own descriptions

```text
|p1= layer: [[Number]] or [[String]]
* [[Number]] - layer number
* [[String]] - layer name
```

Each bullet starts with the type it describes. The first line may be just the
types (as above), empty, or prose ending in "one of:". `**` lines add detail to
the bullet above them.

## Enumerated values

```text
|p2= shape: [[String]] - the shape, can be one of:
* {{hl|"ICON"}}
* {{GVI|arma3|1.60|size= 0.75}} {{hl|"POLYLINE"}}

|r1= [[Number]] - admin state:
* 0 - not an admin
* 1 - voted in admin
```

## Version markers

`{{GVI|game|version|size= 0.75}}` goes immediately before the thing that was
added in that version: a type in a list of alternatives, an element bullet, or
an enum value. Valid games are `ofp`, `ofpe`, `arma1`, `arma2`, `arma2oa`,
`tkoh`, `arma3` and `argo`.

## Event handlers

Event handler pages (`Arma 3: Event Handlers`, `Arma 3: Mission Event Handlers`,
`Arma 3: Eden Editor Event Handlers`) document each handler as a heading
followed by a description, an example and the arguments:

```text
{{ArgTitle|3|Assembled|{{GVI|arma3|2.18}}}}

{{Icon|localArgument|32}}<br>
Triggers when weapon that is moved out of the world is assembled again.

<sqf>
this addEventHandler ["Assembled", {
	params ["_entity", "_unit"];
}];
</sqf>

* entity: [[Object]] - weapon this event is assigned to
* {{GVI|arma3|2.20}} unit: [[Object]] - person who assembled the weapon
```

- The `params [...]` in the example names every argument, in order. Each one
  has a bullet with the same name (without the `_`), in the same order.
- The bullets follow the parameter line format above: `name: [[Type]] - description`.
  An array argument uses `[[Array]] with [a, b]` and `**` bullets for its
  elements, and its elements are not listed in `params [...]`
  (`_array params ["_a", "_b"];` on the next line if needed).
- Use `{{ArgTitle|...|{{GVI|...}}}}` as the heading to give the version a handler
  was added in, and `{{GVI|...}}` before an argument added later.
- `User Interface Event Handlers` only names arguments in `params [...]`; they
  are read with no type.

## Function pages

Function pages (`BIS_fnc_*`) use the command page template. The syntax line
is the call, with the arguments' names:

```text
|s1= [unit, target] call [[BIS_fnc_x]]
|s2= [[BIS_fnc_y]]                      (no arguments: call [[BIS_fnc_y]] works too)
|exec= spawn                             (when it must be spawned)
```

- Each `p` line starts with the argument's name from the syntax line,
  then its type: `|p1= unit: [[Object]] - description`. (A `p` line with only a
  type is named after the argument in the same position, but say the name.)
- Undocumented returns may be `|r1= -`; they are read as "anything".
- `|p21=` is the first argument of the second syntax (`|s2=`).

