ATTACH DATABASE './storage.db' as 'Y';

-- The formats are checked with REGEXP in this file, in the sqlite3 command line
-- tool: load the sqlean regexp extension first (.load src/extensions/regexp.so,
-- see README.md). The schema only checks the structure of the data: this file
-- converts the data of the previous version to the rules of chimitheque_types
-- and chimitheque_back.

PRAGMA foreign_keys=off;

-- Labels: the required texts are trimmed, and the names uppercased. The rows
-- with the same label once trimmed are merged into the one with the lowest id,
-- and their references follow it: the maps below give the id of the merged row
-- of each row of the previous version. A CAS number or a hazard statement
-- merged gets the CMR codes of all its rows, a statement the label of its
-- first row. The people and the entities are never merged: they get their id
-- as suffix.
--
-- Formats: a CAS or CE number of an invalid format or check digit, a hazard or
-- precautionary statement of an invalid format, is not copied (its map gives
-- no id): its products lose it. An invalid optional value (CMR codes, color)
-- becomes NULL.

CREATE TEMP TABLE category_map AS
SELECT category_id AS old_id,
	MIN(category_id) OVER (PARTITION BY TRIM(category_label)) AS new_id
FROM Y.category;

CREATE TEMP TABLE class_of_compound_map AS
SELECT classofcompound_id AS old_id,
	MIN(classofcompound_id) OVER (PARTITION BY TRIM(classofcompound_label)) AS new_id
FROM Y.classofcompound;

-- A CE number: its 6 first digits, not all zeros, weighted 1 to 6 from the
-- left, give the check digit modulo 11, as chimitheque_types checks it.
CREATE TEMP TABLE ce_number_map AS
SELECT cenumber_id AS old_id,
	CASE WHEN label REGEXP '^[0-9]{3}-[0-9]{3}-[0-9]$'
		AND CAST(substr(digits, 1, 6) AS INTEGER) > 0
		AND (1 * substr(digits, 1, 1) + 2 * substr(digits, 2, 1) + 3 * substr(digits, 3, 1)
			+ 4 * substr(digits, 4, 1) + 5 * substr(digits, 5, 1) + 6 * substr(digits, 6, 1)) % 11
			= CAST(substr(digits, 7, 1) AS INTEGER)
		THEN MIN(cenumber_id) OVER (PARTITION BY label) END AS new_id
FROM (
	SELECT cenumber_id,
		COALESCE(TRIM(cenumber_label), '') AS label,
		REPLACE(COALESCE(TRIM(cenumber_label), ''), '-', '') AS digits
	FROM Y.cenumber
);

CREATE TEMP TABLE empirical_formula_map AS
SELECT empiricalformula_id AS old_id,
	MIN(empiricalformula_id) OVER (PARTITION BY TRIM(empiricalformula_label)) AS new_id
FROM Y.empiricalformula;

CREATE TEMP TABLE linear_formula_map AS
SELECT linearformula_id AS old_id,
	MIN(linearformula_id) OVER (PARTITION BY TRIM(linearformula_label)) AS new_id
FROM Y.linearformula;

CREATE TEMP TABLE name_map AS
SELECT name_id AS old_id,
	MIN(name_id) OVER (PARTITION BY UPPER(TRIM(name_label))) AS new_id
FROM Y.name;

CREATE TEMP TABLE physical_state_map AS
SELECT physicalstate_id AS old_id,
	MIN(physicalstate_id) OVER (PARTITION BY TRIM(physicalstate_label)) AS new_id
FROM Y.physicalstate;

CREATE TEMP TABLE producer_map AS
SELECT producer_id AS old_id,
	MIN(producer_id) OVER (PARTITION BY TRIM(producer_label)) AS new_id
FROM Y.producer;

CREATE TEMP TABLE signal_word_map AS
SELECT signalword_id AS old_id,
	MIN(signalword_id) OVER (PARTITION BY TRIM(signalword_label)) AS new_id
FROM Y.signalword;

CREATE TEMP TABLE supplier_map AS
SELECT supplier_id AS old_id,
	MIN(supplier_id) OVER (PARTITION BY TRIM(supplier_label)) AS new_id
FROM Y.supplier;

CREATE TEMP TABLE tag_map AS
SELECT tag_id AS old_id,
	MIN(tag_id) OVER (PARTITION BY TRIM(tag_label)) AS new_id
FROM Y.tag;

-- A producer or supplier reference is merged with the references of the same
-- label of its merged producer or supplier.
CREATE TEMP TABLE producer_ref_map AS
SELECT old_id,
	MIN(old_id) OVER (PARTITION BY producer, label) AS new_id,
	producer,
	label
FROM (
	SELECT producerref_id AS old_id,
		TRIM(producerref_label) AS label,
		COALESCE((SELECT new_id FROM producer_map WHERE producer_map.old_id = producerref.producer), producerref.producer) AS producer
	FROM Y.producerref
);

CREATE TEMP TABLE supplier_ref_map AS
SELECT old_id,
	MIN(old_id) OVER (PARTITION BY supplier, label) AS new_id,
	supplier,
	label
FROM (
	SELECT supplierref_id AS old_id,
		TRIM(supplierref_label) AS label,
		COALESCE((SELECT new_id FROM supplier_map WHERE supplier_map.old_id = supplierref.supplier), supplierref.supplier) AS supplier
	FROM Y.supplierref
);

-- A CAS number, a hazard or precautionary statement is merged with the ones of
-- the same label or reference.
-- A CAS number: its digits before the check digit, not all zeros, weighted 1
-- to 9 from the right, give the check digit modulo 10, as chimitheque_types
-- checks it. A digit before the first one (substr out of the text) counts as 0.
CREATE TEMP TABLE cas_number_map AS
SELECT casnumber_id AS old_id,
	CASE WHEN label REGEXP '^[0-9]{2,7}-[0-9]{2}-[0-9]$'
		AND CAST(substr(digits, 1, length(digits) - 1) AS INTEGER) > 0
		AND (1 * substr(digits, -2, 1) + 2 * substr(digits, -3, 1) + 3 * substr(digits, -4, 1)
			+ 4 * substr(digits, -5, 1) + 5 * substr(digits, -6, 1) + 6 * substr(digits, -7, 1)
			+ 7 * substr(digits, -8, 1) + 8 * substr(digits, -9, 1) + 9 * substr(digits, -10, 1)) % 10
			= CAST(substr(digits, -1, 1) AS INTEGER)
		THEN MIN(casnumber_id) OVER (PARTITION BY label) END AS new_id
FROM (
	SELECT casnumber_id,
		COALESCE(TRIM(casnumber_label), '') AS label,
		REPLACE(COALESCE(TRIM(casnumber_label), ''), '-', '') AS digits
	FROM Y.casnumber
);

CREATE TEMP TABLE hazard_statement_map AS
SELECT hazardstatement_id AS old_id,
	CASE WHEN COALESCE(TRIM(hazardstatement_reference), '') REGEXP '^(?:EU)?H[0-9]{3}[A-Za-z]{0,2}(?:\+(?:EU)?H[0-9]{3}[A-Za-z]{0,2})*$'
		THEN MIN(hazardstatement_id) OVER (PARTITION BY TRIM(hazardstatement_reference)) END AS new_id
FROM Y.hazardstatement;

CREATE TEMP TABLE precautionary_statement_map AS
SELECT precautionarystatement_id AS old_id,
	CASE WHEN COALESCE(TRIM(precautionarystatement_reference), '') REGEXP '^P[0-9]{3}(?:\+P[0-9]{3})*(?:\[\+P[0-9]{3}\])?$'
		THEN MIN(precautionarystatement_id) OVER (PARTITION BY TRIM(precautionarystatement_reference)) END AS new_id
FROM Y.precautionarystatement;

INSERT INTO bookmark (
	bookmark_id,
	person,
	product
)
SELECT bookmark_id,
	person,
	product
FROM Y.bookmark;

INSERT INTO borrowing (
	borrowing_id,
	borrowing_comment,
	person,
	borrower,
	storage
)
SELECT borrowing_id,
	NULLIF(TRIM(borrowing_comment), ''),
	person,
	borrower,
	storage
FROM Y.borrowing
-- Copied before the storages: the rules of the lending (a storage not archived,
-- lent to a person of its entity) do not apply to the borrowings of the
-- previous version. A storage history row can not be borrowed: its borrowing is
-- dropped.
WHERE storage NOT IN (SELECT storage_id FROM Y.storage WHERE storage IS NOT NULL);

INSERT INTO cas_number (
	cas_number_id,
	cas_number_label,
	cas_number_cmr
)
SELECT new_id,
	TRIM(casnumber_label),
	REPLACE(GROUP_CONCAT(DISTINCT CASE WHEN COALESCE(TRIM(casnumber_cmr), '') REGEXP '(?i)^(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT)(?:\s+(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT))*$' THEN TRIM(casnumber_cmr) END ORDER BY CASE WHEN COALESCE(TRIM(casnumber_cmr), '') REGEXP '(?i)^(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT)(?:\s+(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT))*$' THEN TRIM(casnumber_cmr) END), ',', ' ')
FROM Y.casnumber
JOIN cas_number_map ON old_id = casnumber_id
WHERE new_id IS NOT NULL
GROUP BY new_id;

INSERT INTO ce_number (
	ce_number_id,
	ce_number_label
)
SELECT cenumber_id,
	TRIM(cenumber_label)
FROM Y.cenumber
WHERE cenumber_id IN (SELECT new_id FROM ce_number_map WHERE new_id IS NOT NULL);

INSERT INTO category (
	category_id,
	category_label
)
SELECT category_id,
	TRIM(category_label)
FROM Y.category
WHERE category_id IN (SELECT new_id FROM category_map);

INSERT INTO class_of_compound (
	class_of_compound_id,
	class_of_compound_label
)
SELECT classofcompound_id,
	TRIM(classofcompound_label)
FROM Y.classofcompound
WHERE classofcompound_id IN (SELECT new_id FROM class_of_compound_map);

INSERT INTO empirical_formula (
	empirical_formula_id,
	empirical_formula_label
)
SELECT empiricalformula_id,
	TRIM(empiricalformula_label)
FROM Y.empiricalformula
WHERE empiricalformula_id IN (SELECT new_id FROM empirical_formula_map);

INSERT INTO linear_formula (
	linear_formula_id,
	linear_formula_label
)
SELECT linearformula_id,
	TRIM(linearformula_label)
FROM Y.linearformula
WHERE linearformula_id IN (SELECT new_id FROM linear_formula_map);

INSERT INTO entity (
	entity_id,
	entity_name,
	entity_description
)
SELECT entity_id,
	CASE WHEN entity_id = MIN(entity_id) OVER (PARTITION BY TRIM(entity_name)) THEN TRIM(entity_name)
		ELSE TRIM(entity_name) || '_' || entity_id END,
	NULLIF(TRIM(entity_description), '')
FROM Y.entity;

INSERT INTO name (
	name_id,
	name_label
)
SELECT name_id,
	UPPER(TRIM(name_label))
FROM Y.name
WHERE name_id IN (SELECT new_id FROM name_map);

INSERT INTO hazard_statement (
	hazard_statement_id,
	hazard_statement_label,
	hazard_statement_reference,
	hazard_statement_cmr
)
SELECT new_id,
	(SELECT TRIM(first.hazardstatement_label) FROM Y.hazardstatement first
		WHERE first.hazardstatement_id = new_id),
	TRIM(hazardstatement_reference),
	REPLACE(GROUP_CONCAT(DISTINCT CASE WHEN COALESCE(TRIM(hazardstatement_cmr), '') REGEXP '(?i)^(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT)(?:\s+(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT))*$' THEN TRIM(hazardstatement_cmr) END ORDER BY CASE WHEN COALESCE(TRIM(hazardstatement_cmr), '') REGEXP '(?i)^(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT)(?:\s+(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT))*$' THEN TRIM(hazardstatement_cmr) END), ',', ' ')
FROM Y.hazardstatement
JOIN hazard_statement_map ON old_id = hazardstatement_id
WHERE new_id IS NOT NULL
GROUP BY new_id;

-- The permissions of the previous version, converted at the end of this file,
-- once the people, their entities and the managers are copied. An entity of -1
-- means all the entities.
CREATE TEMP TABLE old_permission AS
SELECT person,
	permission_perm_name AS name,
	permission_item_name AS item,
	NULLIF(permission_entity_id, -1) AS entity
FROM Y.permission;

-- The admins of the previous version: all on all the items of all the
-- entities. An admin has no entity, manages no entity and has no permission:
-- their memberships and managed entities are dropped.
CREATE TEMP TABLE old_admin AS
SELECT DISTINCT person FROM old_permission
WHERE name = 'all' AND item = 'all' AND entity IS NULL;

-- The emails are trimmed and lowercased; the people of the same email get
-- their id as suffix, but the one with the lowest id.
INSERT INTO person (person_id, person_email)
SELECT person_id,
	CASE WHEN person_id = MIN(person_id) OVER (PARTITION BY LOWER(TRIM(person_email)))
		THEN LOWER(TRIM(person_email))
		ELSE LOWER(TRIM(person_email)) || '_' || person_id END
FROM Y.person;

INSERT INTO personentities (
	personentities_person_id,
	personentities_entity_id
)
SELECT personentities_person_id, personentities_entity_id
FROM Y.personentities
WHERE personentities_person_id NOT IN (SELECT person FROM old_admin);

-- A manager is a member of the entities they manage.
INSERT INTO personentities (
	personentities_person_id,
	personentities_entity_id
)
SELECT DISTINCT entitypeople_person_id, entitypeople_entity_id
FROM Y.entitypeople
WHERE entitypeople_person_id NOT IN (SELECT person FROM old_admin)
	AND NOT EXISTS (SELECT 1 FROM personentities
		WHERE personentities_person_id = entitypeople_person_id
			AND personentities_entity_id = entitypeople_entity_id);

INSERT into entitypeople (
	entitypeople_entity_id,
	entitypeople_person_id
)
SELECT entitypeople_entity_id, entitypeople_person_id
FROM Y.entitypeople
WHERE entitypeople_person_id NOT IN (SELECT person FROM old_admin);

INSERT into physical_state (
	physical_state_id,
	physical_state_label
)
SELECT physicalstate_id,
	TRIM(physicalstate_label)
FROM Y.physicalstate
WHERE physicalstate_id IN (SELECT new_id FROM physical_state_map);

INSERT INTO precautionary_statement (
	precautionary_statement_id,
	precautionary_statement_label,
	precautionary_statement_reference
)
SELECT new_id,
	(SELECT TRIM(first.precautionarystatement_label) FROM Y.precautionarystatement first
		WHERE first.precautionarystatement_id = new_id),
	TRIM(precautionarystatement_reference)
FROM Y.precautionarystatement
JOIN precautionary_statement_map ON old_id = precautionarystatement_id
WHERE new_id IS NOT NULL
GROUP BY new_id;

INSERT INTO producer (producer_id, producer_label)
SELECT producer_id, TRIM(producer_label)
FROM Y.producer
WHERE producer_id IN (SELECT new_id FROM producer_map);

INSERT INTO producer_ref (
	producer_ref_id,
	producer_ref_label,
	producer
)
SELECT old_id,
	label,
	producer
FROM producer_ref_map
WHERE old_id = new_id;

-- Units: the units of a new database, with their ids (UNITS in
-- chimitheque_defines: keep both lists the same). The units of the previous
-- version had other ids, and wrong multipliers and parents: they are matched
-- by label, and the copied products and storages are given the new ids.
INSERT INTO unit (unit_id, unit_label, unit_multiplier, unit_type, unit) VALUES
	(1, 'L', 1.0, 'quantity', NULL),
	(2, 'mL', 0.001, 'quantity', 1),
	(3, 'µL', 1.0e-06, 'quantity', 1),
	(4, 'g', 1.0, 'quantity', NULL),
	(5, 'kg', 1000.0, 'quantity', 4),
	(7, 'mg', 0.001, 'quantity', 4),
	(8, 'µg', 1.0e-06, 'quantity', 4),
	(9, 'm', 1.0, 'quantity', NULL),
	(10, 'dm', 0.1, 'quantity', 9),
	(11, 'cm', 0.01, 'quantity', 9),
	(12, 'K', 1.0, 'temperature', NULL),
	(13, '°F', 255.928, 'temperature', 12),
	(14, '°C', 274.15, 'temperature', 12),
	(15, 'mM', 1.0, 'concentration', NULL),
	(16, 'nM', 1.0e-06, 'concentration', 15),
	(17, 'µM', 1.0e-03, 'concentration', 15),
	(18, 'g/L', 1.0, 'concentration', NULL),
	(19, 'ng/L', 1.0e-09, 'concentration', 18),
	(20, 'µg/L', 1.0e-06, 'concentration', 18),
	(21, 'mg/L', 1.0e-03, 'concentration', 18),
	(22, '%', 1.0, 'concentration', NULL),
	(23, 'X', 1.0, 'concentration', NULL),
	(24, 'g/mol', 1.0, 'molecular_weight', NULL),
	(25, 'item', 1.0, 'quantity', NULL);

-- The units of the previous version unknown here, e.g. added by hand, are
-- copied with a new id and no parent. A unit with an unknown type can not be:
-- the products and storages using it lose their unit, and get the default one
-- below.
INSERT INTO unit (unit_label, unit_multiplier, unit_type)
SELECT label, unit_multiplier, unit_type
FROM (
	SELECT REPLACE(TRIM(unit_label), '°K', 'K') AS label, unit_id, unit_multiplier, unit_type,
		MIN(unit_id) OVER (PARTITION BY REPLACE(TRIM(unit_label), '°K', 'K')) AS first_id
	FROM Y.unit
	WHERE unit_type IN ('quantity', 'concentration', 'temperature', 'molecular_weight')
		AND unit_multiplier > 0
)
-- Merged by label: the first one is kept.
WHERE unit_id = first_id
	AND label NOT IN (SELECT unit_label FROM unit);

-- The new id and type of each unit of the previous version.
CREATE TEMP TABLE unit_map AS
SELECT old_unit.unit_id AS old_id, new_unit.unit_id AS new_id, new_unit.unit_type AS unit_type
FROM Y.unit old_unit
JOIN unit new_unit ON new_unit.unit_label = REPLACE(TRIM(old_unit.unit_label), '°K', 'K');

-- A value needs its unit, of its type. The products and storages are copied
-- with the new ids of their units, if they have the type of their value; a
-- value without unit, in the previous version or after the mapping, gets a
-- default one: a quantity is a number of items (25), a
-- temperature in °C (14) and a concentration in % (22). The products of the
-- previous version have no concentration unit: all their concentrations get %.

-- Biological products and consumables need a producer reference. The products
-- of the previous version become consumables when they have a number per
-- carton (see their type below): those without a producer reference are given
-- an "unknown" one, of an "unknown" producer, created only when needed.
CREATE TEMP TABLE consumable_without_producer AS
SELECT product_id
FROM Y.product
WHERE product_number_per_carton IS NOT NULL AND product_number_per_carton != 0
	AND producerref IS NULL;

INSERT INTO producer (producer_label)
SELECT 'unknown'
WHERE EXISTS (SELECT 1 FROM consumable_without_producer)
	AND NOT EXISTS (SELECT 1 FROM producer WHERE producer_label = 'unknown');

INSERT OR IGNORE INTO producer_ref (producer_ref_label, producer)
SELECT 'unknown', producer_id
FROM producer
WHERE producer_label = 'unknown'
	AND EXISTS (SELECT 1 FROM consumable_without_producer);

INSERT into product (
	product_id,
	product_type,
	product_specificity,
	product_msds,
	product_restricted,
	product_radioactive,
	product_threed_formula,
	product_twod_formula,
	product_disposal_comment,
	product_remark,
	product_sheet,
	product_concentration,
	product_temperature,
	cas_number,
	ce_number,
	person,
	empirical_formula,
	linear_formula,
	physical_state,
	signal_word,
	name,
	producer_ref,
	unit_temperature,
	unit_concentration,
	category,
	product_number_per_carton,
	product_number_per_bag
)
SELECT product_id,
	-- A consumable has a number per carton, a biological reagent a producer
	-- reference; the other products are chemicals.
	CASE
		WHEN product_number_per_carton IS NOT NULL AND product_number_per_carton != 0 THEN 'cons'
		WHEN producerref IS NOT NULL THEN 'bio'
		ELSE 'chem'
	END,
	NULLIF(TRIM(product_specificity), ''),
	NULLIF(TRIM(product_msds), ''),
	product_restricted,
	product_radioactive,
	NULLIF(TRIM(product_threedformula), ''),
	NULLIF(TRIM(product_twodformula), ''),
	NULLIF(TRIM(product_disposalcomment), ''),
	NULLIF(TRIM(product_remark), ''),
	NULLIF(TRIM(product_sheet), ''),
	product_concentration,
	product_temperature,
	(SELECT new_id FROM cas_number_map WHERE old_id = casnumber),
	(SELECT new_id FROM ce_number_map WHERE old_id = cenumber),
	person,
	COALESCE((SELECT new_id FROM empirical_formula_map WHERE old_id = empiricalformula), empiricalformula),
	COALESCE((SELECT new_id FROM linear_formula_map WHERE old_id = linearformula), linearformula),
	COALESCE((SELECT new_id FROM physical_state_map WHERE old_id = physicalstate), physicalstate),
	COALESCE((SELECT new_id FROM signal_word_map WHERE old_id = signalword), signalword),
	COALESCE((SELECT new_id FROM name_map WHERE old_id = name), name),
	CASE
		WHEN product_id IN (SELECT product_id FROM consumable_without_producer) THEN (
			SELECT producer_ref_id
			FROM producer_ref
			JOIN producer ON producer.producer_id = producer_ref.producer
			WHERE producer_label = 'unknown' AND producer_ref_label = 'unknown'
		)
		ELSE COALESCE((SELECT new_id FROM producer_ref_map WHERE old_id = producerref), producerref)
	END,
	COALESCE(
		(SELECT new_id FROM unit_map WHERE old_id = unit_temperature AND unit_type = 'temperature'),
		CASE WHEN product_temperature IS NOT NULL THEN 14 END
	),
	CASE WHEN product_concentration IS NOT NULL THEN 22 END,
	COALESCE((SELECT new_id FROM category_map WHERE old_id = category), category),
	product_number_per_carton,
	product_number_per_bag
FROM Y.product;

DROP TABLE consumable_without_producer;


INSERT INTO productclassesofcompounds (
	productclassesofcompounds_product_id,
	productclassesofcompounds_class_of_compound_id
)
SELECT DISTINCT productclassofcompound_product_id,
COALESCE((SELECT new_id FROM class_of_compound_map WHERE old_id = productclassofcompound_classofcompound_id), productclassofcompound_classofcompound_id)
FROM Y.productclassofcompound;

INSERT INTO producthazardstatements (
	producthazardstatements_product_id,
	producthazardstatements_hazard_statement_id
)
SELECT DISTINCT producthazardstatements_product_id, new_id
FROM Y.producthazardstatements
JOIN hazard_statement_map ON old_id = producthazardstatements_hazardstatement_id
WHERE new_id IS NOT NULL;

INSERT INTO productprecautionarystatements (
	productprecautionarystatements_product_id,
	productprecautionarystatements_precautionary_statement_id
)
SELECT DISTINCT productprecautionarystatements_product_id, new_id
FROM Y.productprecautionarystatements
JOIN precautionary_statement_map ON old_id = productprecautionarystatements_precautionarystatement_id
WHERE new_id IS NOT NULL;

INSERT INTO productsupplierrefs (
	productsupplierrefs_product_id,
	productsupplierrefs_supplier_ref_id
)
SELECT DISTINCT productsupplierrefs_product_id,
COALESCE((SELECT new_id FROM supplier_ref_map WHERE old_id = productsupplierrefs_supplierref_id), productsupplierrefs_supplierref_id)
FROM Y.productsupplierrefs;

INSERT INTO productsymbols (
	productsymbols_product_id,
	productsymbols_symbol_id
)
SELECT productsymbols_product_id,
productsymbols_symbol_id
FROM Y.productsymbols;

INSERT INTO productsynonyms (
	productsynonyms_product_id,
	productsynonyms_name_id
)
SELECT DISTINCT productsynonyms_product_id,
COALESCE((SELECT new_id FROM name_map WHERE old_id = productsynonyms_name_id), productsynonyms_name_id)
FROM Y.productsynonyms;

INSERT INTO producttags (
	producttags_product_id,
	producttags_tag_id
)
SELECT DISTINCT producttags_product_id, COALESCE((SELECT new_id FROM tag_map WHERE old_id = producttags_tag_id), producttags_tag_id)
FROM Y.producttags;

INSERT INTO signal_word (
	signal_word_id,
	signal_word_label
)
SELECT signalword_id,
	TRIM(signalword_label)
FROM Y.signalword
WHERE signalword_id IN (SELECT new_id FROM signal_word_map);

-- The storages of the previous version are kept wherever they are, in a store
-- location that can store or not.
INSERT INTO storage (
	storage_id,
	storage_creation_date,
	storage_modification_date,
	storage_entry_date,
	storage_exit_date,
	storage_opening_date,
	storage_expiration_date,
	storage_quantity,
	storage_barecode,
	storage_comment,
	storage_reference,
	storage_batch_number,
	storage_to_destroy,
	storage_archive,
	storage_qrcode,
	storage_concentration,
	storage_number_of_bag,
	storage_number_of_carton,
	person,
	product,
	store_location,
	unit_concentration,
	unit_quantity,
	supplier,
	storage
)
-- A history row belongs to a current storage: one of another history row goes
-- to the current storage of the latter.
WITH RECURSIVE history_parent (id, parent_id) AS (
	SELECT storage_id, storage FROM Y.storage
	WHERE storage IS NOT NULL
	UNION
	SELECT history_parent.id, parent.storage FROM history_parent
	JOIN Y.storage parent ON parent.storage_id = history_parent.parent_id
	WHERE parent.storage IS NOT NULL
)
SELECT storage_id,
CAST(unixepoch(storage_creationdate) AS INTEGER) AS storage_creation_date,
CAST(unixepoch(storage_modificationdate) AS INTEGER) AS storage_modification_date,
CAST(unixepoch(storage_entrydate) AS INTEGER) AS storage_entry_date,
CAST(unixepoch(storage_exitdate) AS INTEGER) AS storage_exit_date,
CAST(unixepoch(storage_openingdate) AS INTEGER) AS storage_opening_date,
CAST(unixepoch(storage_expirationdate) AS INTEGER) AS storage_expiration_date,
storage_quantity,
NULLIF(TRIM(storage_barecode), ''),
NULLIF(TRIM(storage_comment), ''),
NULLIF(TRIM(storage_reference), ''),
NULLIF(TRIM(storage_batchnumber), ''),
storage_todestroy,
storage_archive,
storage_qrcode,
storage_concentration,
storage_number_of_bag,
storage_number_of_carton,
person,
product,
storelocation,
COALESCE(
	(SELECT new_id FROM unit_map WHERE old_id = unit_concentration AND unit_type = 'concentration'),
	CASE WHEN storage_concentration IS NOT NULL THEN 22 END
),
COALESCE(
	(SELECT new_id FROM unit_map WHERE old_id = unit_quantity AND unit_type = 'quantity'),
	CASE WHEN storage_quantity IS NOT NULL THEN 25 END
),
COALESCE((SELECT new_id FROM supplier_map WHERE old_id = supplier), supplier),
COALESCE(
	(SELECT history_parent.parent_id FROM history_parent
		JOIN Y.storage current_storage ON current_storage.storage_id = history_parent.parent_id
		WHERE history_parent.id = old_storage.storage_id AND current_storage.storage IS NULL),
	storage
)
FROM Y.storage old_storage;

DROP TABLE unit_map;

UPDATE storage SET storage_to_destroy = 0 WHERE storage_to_destroy is NULL;

-- A store location is in the entity of its parent, and not inside itself:
-- one in another entity than its parent, or inside itself, loses its parent.
INSERT INTO store_location (
	store_location_id,
	store_location_name,
	store_location_color,
	store_location_can_store,
	store_location_full_path,
	entity,
	store_location
)
WITH RECURSIVE ancestor (id, ancestor_id) AS (
	SELECT storelocation_id, storelocation FROM Y.storelocation
	WHERE storelocation IS NOT NULL
	UNION
	SELECT ancestor.id, parent.storelocation FROM ancestor
	JOIN Y.storelocation parent ON parent.storelocation_id = ancestor.ancestor_id
	WHERE parent.storelocation IS NOT NULL
)
SELECT child.storelocation_id,
	TRIM(child.storelocation_name),
	CASE WHEN COALESCE(TRIM(child.storelocation_color), '') REGEXP '^#[0-9A-Fa-f]{6}$' THEN TRIM(child.storelocation_color) END,
	child.storelocation_canstore,
	child.storelocation_fullpath,
	child.entity,
	CASE
		WHEN EXISTS (SELECT 1 FROM ancestor
			WHERE id = child.storelocation_id AND ancestor_id = child.storelocation_id) THEN NULL
		WHEN (SELECT entity FROM Y.storelocation parent
			WHERE parent.storelocation_id = child.storelocation) <> child.entity THEN NULL
		ELSE child.storelocation
	END
FROM Y.storelocation child;

INSERT INTO supplier (supplier_id, supplier_label)
SELECT supplier_id, TRIM(supplier_label)
FROM Y.supplier
WHERE supplier_id IN (SELECT new_id FROM supplier_map);

INSERT INTO supplier_ref (
	supplier_ref_id,
	supplier_ref_label,
	supplier
)
SELECT old_id,
	label,
	supplier
FROM supplier_ref_map
WHERE old_id = new_id;

INSERT INTO symbol (symbol_label) VALUES ('GHS01'), ('GHS02'), ('GHS03'), ('GHS04'), ('GHS05'), ('GHS06'), ('GHS07'), ('GHS08'), ('GHS09');

INSERT INTO tag (
	tag_id,
	tag_label
)
SELECT tag_id,
	TRIM(tag_label)
FROM Y.tag
WHERE tag_id IN (SELECT new_id FROM tag_map);


-- Permissions: admins have none, their rights come from their role; managers
-- only on the storages of the entities they do not manage; a person with no
-- entity has no right. See PERMISSIONS.md.

-- Admins: all on all the items of all the entities.
INSERT INTO admin (admin_person_id)
SELECT person FROM old_admin;
DROP TABLE old_admin;

-- The regular people: members of an entity, neither admin nor manager.
CREATE TEMP TABLE regular_person AS
SELECT DISTINCT personentities_person_id AS person FROM personentities
WHERE personentities_person_id NOT IN (SELECT admin_person_id FROM admin)
	AND personentities_person_id NOT IN (SELECT entitypeople_person_id FROM entitypeople);

-- The storages permissions of the members (managers included, admins aside),
-- on their entities only, but the ones they manage: a permission on all the
-- entities becomes one on each of their entities. One permission per entity,
-- w first: w includes r.
CREATE TEMP TABLE member_entity AS
SELECT DISTINCT personentities_person_id AS person, personentities_entity_id AS entity
FROM personentities
WHERE personentities_person_id NOT IN (SELECT admin_person_id FROM admin)
	AND NOT EXISTS (SELECT 1 FROM entitypeople
		WHERE entitypeople_person_id = personentities_person_id
			AND entitypeople_entity_id = personentities_entity_id);

INSERT OR IGNORE INTO permission (person, permission_name, permission_item, permission_entity)
SELECT DISTINCT o.person, 'w', 'storages', m.entity
FROM old_permission o
JOIN member_entity m ON m.person = o.person
	AND (o.entity IS NULL OR o.entity = m.entity)
WHERE o.item IN ('storages', 'all') AND o.name IN ('w', 'all');

INSERT OR IGNORE INTO permission (person, permission_name, permission_item, permission_entity)
SELECT DISTINCT o.person, 'r', 'storages', m.entity
FROM old_permission o
JOIN member_entity m ON m.person = o.person
	AND (o.entity IS NULL OR o.entity = m.entity)
WHERE o.item IN ('storages', 'all') AND o.name = 'r';

DROP TABLE member_entity;

-- Writing the products.
INSERT OR IGNORE INTO permission (person, permission_name, permission_item, permission_entity)
SELECT DISTINCT o.person, 'w', 'products', NULL
FROM old_permission o
JOIN regular_person r ON r.person = o.person
WHERE o.item IN ('products', 'all') AND o.name IN ('w', 'all');

-- Reading the restricted products: writing the products read them too in the
-- previous version.
INSERT OR IGNORE INTO permission (person, permission_name, permission_item, permission_entity)
SELECT DISTINCT o.person, 'r', 'rproducts', NULL
FROM old_permission o
JOIN regular_person r ON r.person = o.person
WHERE (o.item = 'rproducts' AND o.name IN ('r', 'w', 'all'))
	OR (o.item IN ('products', 'all') AND o.name IN ('w', 'all'));

-- Reading the products, the entities and the people comes with being a member;
-- the other permissions (n, b, people, entities, store_locations) are dropped.
DROP TABLE regular_person;
DROP TABLE old_permission;

DROP TABLE category_map;
DROP TABLE class_of_compound_map;
DROP TABLE ce_number_map;
DROP TABLE empirical_formula_map;
DROP TABLE linear_formula_map;
DROP TABLE name_map;
DROP TABLE physical_state_map;
DROP TABLE producer_map;
DROP TABLE signal_word_map;
DROP TABLE supplier_map;
DROP TABLE tag_map;
DROP TABLE producer_ref_map;
DROP TABLE supplier_ref_map;
DROP TABLE cas_number_map;
DROP TABLE hazard_statement_map;
DROP TABLE precautionary_statement_map;

PRAGMA user_version=10;
PRAGMA foreign_keys=on;
