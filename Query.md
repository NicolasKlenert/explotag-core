### Query Rules

A query is a list of tag relations with boolean operators conatinating them.
A tag relation is a condition the file must fulfill. This can be either 
- the existence of the tag
- the existance of the tag and some specific condition on its payload
- the non-existence of the tag

For example the following query
```
tag1 !tag2 tag3=2024
```
returns all files which have a tag1, no tag2 and the date payload of tag3 has the year 2024.

Conditions on payload can currently be =, <, > <=, >=.

If no boolean operator is given between tag relations, an implicit AND is used.
Other options are an explicit AND (&) and an explicit OR (|). 
The explicit boolean operation have the same precedence as one is used to: the explicit AND is stronger than OR.
However the implicit AND is weaker, such that the query
```
tag1 tag2 | tag3 & tag4 
```
returns files which contain `tag1 and ( tag2 or (tag3 and tag4))`.