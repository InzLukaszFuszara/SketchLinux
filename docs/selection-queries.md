# Selection queries

A query selects elements by their properties, for example:

```text
face.area < 1 mm²
edge.length >= 2,5 cm and z > 10
kind == "body" and tag == "Furniture" and not locked
face.normal.z < -0.9 or (face.vertices > 4 and face.area > 100 mm²)
```

You can type a query in the app (Select tab → **Query**, or Ctrl+F) or run one from a script:

```ruby
doc.selection.query("face.area < 1 mm²")                 # replace the selection
doc.selection.query("edge.length > 1\"", operator: :add)   # add to it
SketchLinux::SelectionSet.create("Small faces", query: "face.area < 5 mm²") # a live set
```

A query is also a selection method. It is recorded in the selection history, and a live
selection set computes it again every time the set is used. The language can only compare
values, so a query never changes the document and never runs code.

## Grammar

```text
query      = or
or         = and { ("or" | "||") and }
and        = not { ("and" | "&&") not }
not        = ("not" | "!") not | comparison
comparison = operand [ op operand ] | "(" query ")"
op         = "<" | "<=" | "≤" | ">" | ">=" | "≥" | "==" | "=" | "!=" | "≠"
operand    = property | number [ unit [ power ] ] | "\"" text "\"" | "true" | "false"
power      = "²" | "³" | "^" digit
```

- Keywords and property names are case-insensitive. Strings compare without regard to case.
- Numbers accept a decimal point or a decimal comma (`2.5` or `2,5`) and a leading minus
  (`normal.z < -0.9`).
- If a comparison has no operator, the property must be true on its own, e.g. `locked` or
  `not visible`.

## Properties

You can prefix a property with a kind: `face.`, `edge.`, `vertex.`, `body.`, `group.` or
`instance.` (plural forms are also accepted). The prefix limits the query to elements of that
kind. A query with no prefix and no `kind == "…"` looks at every kind that the filter bar
allows.

| Property | Kinds | Value |
|---|---|---|
| `kind` | all | `"vertex"`, `"edge"`, `"face"`, `"body"`, `"group"`, `"instance"` |
| `area` | faces | area (length²) |
| `length` | edges | length |
| `size` | all with a size | the area of a face or the length of an edge |
| `x`, `y`, `z` | all with geometry | centre of the element |
| `normal.x`, `normal.y`, `normal.z` | faces | unit normal in world space (no unit) |
| `vertices` | faces, bodies | number of vertices |
| `faces` | bodies | number of faces |
| `tag` (`tags`) | all | the names of the tags on the element, including tags it gets from its parents; `==` is true if any of them matches |
| `name` | objects, tags, sets, planes | name |
| `visible`, `locked` | all | whether tags hide or lock the element |
| `material` | all | the empty string until materials arrive in M8 |

## Units

When a number has a unit, the unit is converted to millimetres. Powers apply to areas and
volumes: `1 cm²` is 100 mm², and `1 in^2` is 645.16 mm². The units are `mm`, `cm`, `m`, `in`
(also `"` or `″`) and `ft` (also `'` or `′`). A number **without** a unit is in the
document's unit, raised to the power of the property it is compared with. So in a document
in centimetres, `face.area < 2` means 2 cm².

## Errors

A query that cannot be read is refused, and the error names the column where reading
stopped. Columns are counted from 0 and point to the character. For example:

| Query | Message | Column |
|---|---|---|
| `face.area < ` | The query ends too early | 12 |
| `(area < 1` | A closing parenthesis is missing | 9 |
| `name == "x` | The text in quotes is not closed | 8 |
| `area < 1 }` | Unexpected character in the query | 9 |
| `area 1` | Unexpected text after the query | 5 |

Messages are translated. Scripts get the English `message_id` in the error's `data`, along
with the `column`.
