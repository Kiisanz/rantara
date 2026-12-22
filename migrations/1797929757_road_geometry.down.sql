-- Back to straight lines between the segment's nodes.
UPDATE segments s
SET geom = ST_MakeLine(f.geom, t.geom)
FROM nodes f, nodes t
WHERE f.id = s.from_node AND t.id = s.to_node;
