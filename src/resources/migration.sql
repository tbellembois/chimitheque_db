ATTACH DATABASE './storage.db' as 'Y';

PRAGMA foreign_keys=off;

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
	borrowing_comment,
	person,
	borrower,
	storage
FROM Y.borrowing;

INSERT INTO cas_number (
	cas_number_id,
	cas_number_label,
	cas_number_cmr
)
SELECT casnumber_id,
	casnumber_label,
	casnumber_cmr
FROM Y.casnumber;

INSERT INTO ce_number (
	ce_number_id,
	ce_number_label
)
SELECT cenumber_id,
	cenumber_label
FROM Y.cenumber;

INSERT INTO category (
	category_id,
	category_label
)
SELECT category_id,
	category_label
FROM Y.category;

INSERT INTO class_of_compound (
	class_of_compound_id,
	class_of_compound_label
)
SELECT classofcompound_id,
	classofcompound_label
FROM Y.classofcompound;

INSERT INTO empirical_formula (
	empirical_formula_id,
	empirical_formula_label
)
SELECT empiricalformula_id,
	empiricalformula_label
FROM Y.empiricalformula;

INSERT INTO linear_formula (
	linear_formula_id,
	linear_formula_label
)
SELECT linearformula_id,
	linearformula_label
FROM Y.linearformula;

INSERT INTO entity (
	entity_id,
	entity_name,
	entity_description
)
SELECT entity_id,
	entity_name,
	entity_description
FROM Y.entity;

INSERT INTO name (
	name_id,
	name_label
)
SELECT name_id,
	name_label
FROM Y.name;

INSERT into entitypeople (
	entitypeople_entity_id,
	entitypeople_person_id
)
SELECT entitypeople_entity_id, entitypeople_person_id
FROM Y.entitypeople;

INSERT INTO hazard_statement (
	hazard_statement_id,
	hazard_statement_label,
	hazard_statement_reference,
	hazard_statement_cmr
)
SELECT hazardstatement_id,
	hazardstatement_label,
	hazardstatement_reference,
	hazardstatement_cmr
FROM Y.hazardstatement;

-- The permissions of the previous version, converted at the end of this file,
-- once the people, their entities and the managers are copied. An entity of -1
-- means all the entities.
CREATE TEMP TABLE old_permission AS
SELECT person,
	permission_perm_name AS name,
	permission_item_name AS item,
	NULLIF(permission_entity_id, -1) AS entity
FROM Y.permission;

-- Step 1: Try to insert normally
INSERT OR IGNORE INTO person (person_id, person_email)
SELECT person_id, LOWER(person_email)
FROM Y.person;

-- Step 2: Insert conflicting rows with modified email
INSERT INTO person (person_id, person_email)
SELECT
    person_id,
    LOWER(person_email) || '_' || person_id
FROM Y.person
WHERE LOWER(person_email) IN (
    SELECT LOWER(person_email)
    FROM Y.person
    GROUP BY LOWER(person_email)
    HAVING COUNT(*) > 1
)
AND person_id NOT IN (
    SELECT person_id FROM person
);

INSERT INTO personentities (
	personentities_person_id,
	personentities_entity_id
)
SELECT personentities_person_id, personentities_entity_id
FROM Y.personentities;

INSERT into physical_state (
	physical_state_id,
	physical_state_label
)
SELECT physicalstate_id,
	physicalstate_label
FROM Y.physicalstate;

INSERT INTO precautionary_statement (
	precautionary_statement_id,
	precautionary_statement_label,
	precautionary_statement_reference
)
SELECT precautionarystatement_id,
	precautionarystatement_label,
	precautionarystatement_reference
FROM Y.precautionarystatement;

-- Step 1: Try to insert normally
INSERT OR IGNORE INTO producer (producer_id, producer_label)
SELECT producer_id, producer_label
FROM Y.producer;

-- Step 2: Insert conflicting rows with modified label
INSERT INTO producer (producer_id, producer_label)
SELECT
    producer_id,
    producer_label || '_' || producer_id
FROM Y.producer
WHERE producer_label IN (
    SELECT producer_label
    FROM Y.producer
    GROUP BY producer_label
    HAVING COUNT(*) > 1
)
AND producer_id NOT IN (
    SELECT producer_id FROM producer
);

INSERT INTO producer_ref (
	producer_ref_id,
	producer_ref_label,
	producer
)
SELECT producerref_id,
	producerref_label,
	producer
FROM Y.producerref;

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
SELECT unit_label, unit_multiplier, unit_type
FROM Y.unit
WHERE REPLACE(unit_label, '°K', 'K') NOT IN (SELECT unit_label FROM unit)
	AND unit_type IN ('quantity', 'concentration', 'temperature', 'molecular_weight')
	AND unit_multiplier > 0;

-- The new id of each unit of the previous version.
CREATE TEMP TABLE unit_map AS
SELECT old_unit.unit_id AS old_id, new_unit.unit_id AS new_id
FROM Y.unit old_unit
JOIN unit new_unit ON new_unit.unit_label = REPLACE(old_unit.unit_label, '°K', 'K');

-- A value needs its unit. The products and storages are copied with the new
-- ids of their units; a value without unit, in the previous version or after
-- the mapping, gets a default one: a quantity is a number of items (25), a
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
	product_specificity,
	product_msds,
	product_restricted,
	product_radioactive,
	product_threedformula,
	product_twodformula,
	product_disposalcomment,
	product_remark,
	product_sheet,
	product_concentration,
	product_temperature,
	casnumber,
	cenumber,
	person,
	empiricalformula,
	linearformula,
	physicalstate,
	signalword,
	name,
	CASE
		WHEN product_id IN (SELECT product_id FROM consumable_without_producer) THEN (
			SELECT producer_ref_id
			FROM producer_ref
			JOIN producer ON producer.producer_id = producer_ref.producer
			WHERE producer_label = 'unknown' AND producer_ref_label = 'unknown'
		)
		ELSE producerref
	END,
	COALESCE(
		(SELECT new_id FROM unit_map WHERE old_id = unit_temperature),
		CASE WHEN product_temperature IS NOT NULL THEN 14 END
	),
	CASE WHEN product_concentration IS NOT NULL THEN 22 END,
	category,
	product_number_per_carton,
	product_number_per_bag
FROM Y.product;

DROP TABLE consumable_without_producer;


INSERT INTO productclassesofcompounds (
	productclassesofcompounds_product_id,
	productclassesofcompounds_class_of_compound_id
)
SELECT productclassofcompound_product_id,
productclassofcompound_classofcompound_id
FROM Y.productclassofcompound;

INSERT INTO producthazardstatements (
	producthazardstatements_product_id,
	producthazardstatements_hazard_statement_id
)
SELECT producthazardstatements_product_id,
producthazardstatements_hazardstatement_id
FROM Y.producthazardstatements;

INSERT INTO productprecautionarystatements (
	productprecautionarystatements_product_id,
	productprecautionarystatements_precautionary_statement_id
)
SELECT productprecautionarystatements_product_id,
productprecautionarystatements_precautionarystatement_id
FROM Y.productprecautionarystatements;

INSERT INTO productsupplierrefs (
	productsupplierrefs_product_id,
	productsupplierrefs_supplier_ref_id
)
SELECT productsupplierrefs_product_id,
productsupplierrefs_supplierref_id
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
SELECT productsynonyms_product_id,
productsynonyms_name_id
FROM Y.productsynonyms;

INSERT INTO producttags (
	producttags_product_id,
	producttags_tag_id
)
SELECT producttags_product_id, producttags_tag_id
FROM Y.producttags;

INSERT INTO signal_word (
	signal_word_id,
	signal_word_label
)
SELECT signalword_id,
	signalword_label
FROM Y.signalword;

-- The storages are copied before the store locations: the trigger refusing a
-- storage in a store location that can not store finds no store location, and
-- the storages of the previous version are kept wherever they are.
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
SELECT storage_id,
CAST(unixepoch(storage_creationdate) AS INTEGER) AS storage_creation_date,
CAST(unixepoch(storage_modificationdate) AS INTEGER) AS storage_modification_date,
CAST(unixepoch(storage_entrydate) AS INTEGER) AS storage_entry_date,
CAST(unixepoch(storage_exitdate) AS INTEGER) AS storage_exit_date,
CAST(unixepoch(storage_openingdate) AS INTEGER) AS storage_opening_date,
CAST(unixepoch(storage_expirationdate) AS INTEGER) AS storage_expiration_date,
storage_quantity,
storage_barecode,
storage_comment,
storage_reference,
storage_batchnumber,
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
	(SELECT new_id FROM unit_map WHERE old_id = unit_concentration),
	CASE WHEN storage_concentration IS NOT NULL THEN 22 END
),
COALESCE(
	(SELECT new_id FROM unit_map WHERE old_id = unit_quantity),
	CASE WHEN storage_quantity IS NOT NULL THEN 25 END
),
supplier,
storage
FROM Y.storage;

DROP TABLE unit_map;

UPDATE storage SET storage_to_destroy = 0 WHERE storage_to_destroy is NULL;

INSERT INTO store_location (
	store_location_id,
	store_location_name,
	store_location_color,
	store_location_can_store,
	store_location_full_path,
	entity,
	store_location
)
SELECT storelocation_id,
	storelocation_name,
	storelocation_color,
	storelocation_canstore,
	storelocation_fullpath,
	entity,
	storelocation
FROM Y.storelocation;

-- Step 1: Try to insert normally
INSERT OR IGNORE INTO supplier (supplier_id, supplier_label)
SELECT supplier_id, supplier_label
FROM Y.supplier;

-- Step 2: Insert conflicting rows with modified label
INSERT INTO supplier (supplier_id, supplier_label)
SELECT
    supplier_id,
    supplier_label || '_' || supplier_id
FROM Y.supplier
WHERE supplier_label IN (
    SELECT supplier_label
    FROM Y.supplier
    GROUP BY supplier_label
    HAVING COUNT(*) > 1
)
AND supplier_id NOT IN (
    SELECT supplier_id FROM supplier
);

INSERT INTO supplier_ref (
	supplier_ref_id,
	supplier_ref_label,
	supplier
)
SELECT supplierref_id,
	supplierref_label,
	supplier
FROM Y.supplierref;

INSERT INTO symbol (symbol_label) VALUES ('GHS01'), ('GHS02'), ('GHS03'), ('GHS04'), ('GHS05'), ('GHS06'), ('GHS07'), ('GHS08'), ('GHS09');

INSERT INTO tag (
	tag_id,
	tag_label
)
SELECT tag_id,
	tag_label
FROM Y.tag;


-- Permissions: admins have none, their rights come from their role; managers
-- only on the storages of the entities they do not manage; a person with no
-- entity has no right. See PERMISSIONS.md.

-- Admins: all on all the items of all the entities.
INSERT OR IGNORE INTO admin (admin_person_id)
SELECT DISTINCT person FROM old_permission
WHERE name = 'all' AND item = 'all' AND entity IS NULL;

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

PRAGMA user_version=10;
PRAGMA foreign_keys=on;
