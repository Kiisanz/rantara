DELETE FROM segments
WHERE corridor_id IN (
    'garut_caringin', 'garut_gedebage', 'garut_kramat_jati',
    'cianjur_caringin', 'cianjur_gedebage', 'cianjur_kramat_jati_puncak'
);
DELETE FROM corridors
WHERE id IN (
    'garut_caringin', 'garut_gedebage', 'garut_kramat_jati',
    'cianjur_caringin', 'cianjur_gedebage', 'cianjur_kramat_jati_puncak'
);
DELETE FROM nodes
WHERE id IN (
    'garut', 'cianjur', 'nagreg', 'cileunyi', 'padalarang', 'cikampek', 'ciawi',
    'caringin', 'gedebage', 'kramat_jati'
);
