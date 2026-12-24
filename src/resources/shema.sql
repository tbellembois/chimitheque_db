BEGIN TRANSACTION;

-- The required texts are not empty and trimmed; the optional texts are NULL,
-- or not empty and trimmed, as chimitheque_types saves them. The formats
-- (CAS and CE numbers, GHS references, CMR codes, colors, InChI and InChIKey)
-- are checked with REGEXP: open the database with the regexp function
-- registered (init::register_regex_functions), or the sqlean regexp extension
-- loaded (src/extensions/regexp.so) in the sqlite3 command line tool.
-- The check digits of the CAS and CE numbers are checked by chimitheque_types
-- only.

CREATE TABLE IF NOT EXISTS "bookmark" (
	"bookmark_id"	INTEGER,
	"person"	INTEGER NOT NULL,
	"product"	INTEGER NOT NULL,
	PRIMARY KEY("bookmark_id"),
	UNIQUE("person", "product"),
	FOREIGN KEY("person") REFERENCES "person"("person_id") ON DELETE CASCADE,
	FOREIGN KEY("product") REFERENCES "product"("product_id") ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS "borrowing" (
	"borrowing_id"	INTEGER,
	"borrowing_comment"	TEXT CHECK ("borrowing_comment" IS NULL OR ("borrowing_comment" <> '' AND "borrowing_comment" = trim("borrowing_comment"))),
	"person"	INTEGER NOT NULL,
	"borrower"	INTEGER NOT NULL,
	"storage"	INTEGER NOT NULL UNIQUE,
	PRIMARY KEY("borrowing_id"),
	FOREIGN KEY("borrower") REFERENCES "person"("person_id") ON DELETE CASCADE,
	FOREIGN KEY("person") REFERENCES "person"("person_id") ON DELETE CASCADE,
	FOREIGN KEY("storage") REFERENCES "storage"("storage_id") ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS "cas_number" (
	"cas_number_id"	INTEGER,
	"cas_number_label"	TEXT NOT NULL UNIQUE CHECK ("cas_number_label" <> '' AND "cas_number_label" = trim("cas_number_label") AND "cas_number_label" REGEXP '^[0-9]{2,7}-[0-9]{2}-[0-9]$'),
	"cas_number_cmr"	TEXT CHECK ("cas_number_cmr" IS NULL OR ("cas_number_cmr" <> '' AND "cas_number_cmr" = trim("cas_number_cmr") AND "cas_number_cmr" REGEXP '(?i)^(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT)(?:\s+(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT))*$')),
	PRIMARY KEY("cas_number_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "ce_number" (
	"ce_number_id"	INTEGER,
	"ce_number_label"	TEXT NOT NULL UNIQUE CHECK ("ce_number_label" <> '' AND "ce_number_label" = trim("ce_number_label") AND "ce_number_label" REGEXP '^[0-9]{3}-[0-9]{3}-[0-9]$'),
	PRIMARY KEY("ce_number_id")
) STRICT;

-- defined in chimitheque_defines: CATEGORIES
CREATE TABLE IF NOT EXISTS "category" (
	"category_id"	INTEGER,
	"category_label"	TEXT NOT NULL UNIQUE CHECK ("category_label" <> '' AND "category_label" = trim("category_label")),
	PRIMARY KEY("category_id")
) STRICT;


-- defined in chimitheque_defines: CLASSES_OF_COMPOUNDS
CREATE TABLE IF NOT EXISTS "class_of_compound" (
	"class_of_compound_id"	INTEGER,
	"class_of_compound_label"	TEXT NOT NULL UNIQUE CHECK ("class_of_compound_label" <> '' AND "class_of_compound_label" = trim("class_of_compound_label")),
	PRIMARY KEY("class_of_compound_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "empirical_formula" (
	"empirical_formula_id"	INTEGER,
	"empirical_formula_label"	TEXT NOT NULL UNIQUE CHECK ("empirical_formula_label" <> '' AND "empirical_formula_label" = trim("empirical_formula_label")),
	PRIMARY KEY("empirical_formula_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "linear_formula" (
	"linear_formula_id"	INTEGER,
	"linear_formula_label"	TEXT NOT NULL UNIQUE CHECK ("linear_formula_label" <> '' AND "linear_formula_label" = trim("linear_formula_label")),
	PRIMARY KEY("linear_formula_id")
) STRICT;

-- defined in ghscode_11.txt
-- skip the first line
-- each line are tabs separated hazard statements if starting with a H
-- first item is the hazard_statement_reference
-- second item is the hazard_statement_label
CREATE TABLE IF NOT EXISTS "hazard_statement" (
	"hazard_statement_id"	INTEGER,
	"hazard_statement_label"	TEXT NOT NULL CHECK ("hazard_statement_label" <> '' AND "hazard_statement_label" = trim("hazard_statement_label")),
	"hazard_statement_reference"	TEXT NOT NULL UNIQUE CHECK ("hazard_statement_reference" <> '' AND "hazard_statement_reference" = trim("hazard_statement_reference") AND "hazard_statement_reference" REGEXP '^(?:EU)?H[0-9]{3}[A-Za-z]{0,2}(?:\+(?:EU)?H[0-9]{3}[A-Za-z]{0,2})*$'),
	"hazard_statement_cmr"	TEXT CHECK ("hazard_statement_cmr" IS NULL OR ("hazard_statement_cmr" <> '' AND "hazard_statement_cmr" = trim("hazard_statement_cmr") AND "hazard_statement_cmr" REGEXP '(?i)^(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT)(?:\s+(?:C1A|C1B|C2|M1A|M1B|M2|R1A|R1B|R2|LACT))*$')),
	PRIMARY KEY("hazard_statement_id")
) STRICT;

-- defined in ghscode_11.txt
-- skip the first line
-- each line are tabs separated precautionary statements if starting with a P
-- first item is the precautionary_statement_reference
-- second item is the precautionary_statement_label
CREATE TABLE IF NOT EXISTS "precautionary_statement" (
	"precautionary_statement_id"	INTEGER,
	"precautionary_statement_label"	TEXT NOT NULL CHECK ("precautionary_statement_label" <> '' AND "precautionary_statement_label" = trim("precautionary_statement_label")),
	"precautionary_statement_reference"	TEXT NOT NULL UNIQUE CHECK ("precautionary_statement_reference" <> '' AND "precautionary_statement_reference" = trim("precautionary_statement_reference") AND "precautionary_statement_reference" REGEXP '^P[0-9]{3}(?:\+P[0-9]{3})*(?:\[\+P[0-9]{3}\])?$'),
	PRIMARY KEY("precautionary_statement_id")
) STRICT;

-- defined in chimitheque_defines: PHYSICAL_STATES
CREATE TABLE IF NOT EXISTS "physical_state" (
	"physical_state_id"	INTEGER,
	"physical_state_label"	TEXT NOT NULL UNIQUE CHECK ("physical_state_label" <> '' AND "physical_state_label" = trim("physical_state_label")),
	PRIMARY KEY("physical_state_id")
) STRICT;

-- defined in chimitheque_defines: SIGNAL_WORDS
CREATE TABLE IF NOT EXISTS "signal_word" (
	"signal_word_id"	INTEGER,
	"signal_word_label"	TEXT NOT NULL UNIQUE CHECK ("signal_word_label" <> '' AND "signal_word_label" = trim("signal_word_label")),
	PRIMARY KEY("signal_word_id")
) STRICT;

-- defined in chimitheque_defines: SYMBOLS
CREATE TABLE IF NOT EXISTS "symbol" (
	"symbol_id"	INTEGER,
	"symbol_label"	TEXT NOT NULL UNIQUE CHECK ("symbol_label" <> '' AND "symbol_label" = trim("symbol_label")),
	PRIMARY KEY("symbol_id")
) STRICT;

-- defined in chimitheque_defines: TAGS
CREATE TABLE IF NOT EXISTS "tag" (
	"tag_id"	INTEGER,
	"tag_label"	TEXT NOT NULL UNIQUE CHECK ("tag_label" <> '' AND "tag_label" = trim("tag_label")),
	PRIMARY KEY("tag_id")
) STRICT;

-- defined in chimitheque_defines: PRODUCERS
CREATE TABLE IF NOT EXISTS "producer" (
	"producer_id"	INTEGER,
	"producer_label"	TEXT NOT NULL UNIQUE CHECK ("producer_label" <> '' AND "producer_label" = trim("producer_label")),
	PRIMARY KEY("producer_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "producer_ref" (
	"producer_ref_id"	INTEGER,
	"producer_ref_label"	TEXT NOT NULL CHECK ("producer_ref_label" <> '' AND "producer_ref_label" = trim("producer_ref_label")),
	"producer"	INTEGER NOT NULL,
	PRIMARY KEY("producer_ref_id"),
	UNIQUE("producer", "producer_ref_label"),
	FOREIGN KEY("producer") REFERENCES "producer"("producer_id") ON DELETE CASCADE
) STRICT;

-- defined in chimitheque_defines: SUPPLIERS
CREATE TABLE IF NOT EXISTS "supplier" (
	"supplier_id"	INTEGER,
	"supplier_label"	TEXT NOT NULL UNIQUE CHECK ("supplier_label" <> '' AND "supplier_label" = trim("supplier_label")),
	PRIMARY KEY("supplier_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "supplier_ref" (
	"supplier_ref_id"	INTEGER,
	"supplier_ref_label"	TEXT NOT NULL CHECK ("supplier_ref_label" <> '' AND "supplier_ref_label" = trim("supplier_ref_label")),
	"supplier"	INTEGER NOT NULL,
	PRIMARY KEY("supplier_ref_id"),
	UNIQUE("supplier", "supplier_ref_label"),
	FOREIGN KEY("supplier") REFERENCES "supplier"("supplier_id") ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS "name" (
	"name_id"	INTEGER,
	-- In uppercase, as chimitheque_types saves it.
	"name_label"	TEXT NOT NULL UNIQUE CHECK ("name_label" <> '' AND "name_label" = trim("name_label") AND "name_label" = upper("name_label")),
	PRIMARY KEY("name_id")
) STRICT;

-- defined in chimitheque_defines: UNITS
CREATE TABLE IF NOT EXISTS "unit" (
	"unit_id"	INTEGER,
	"unit_label"	TEXT NOT NULL UNIQUE CHECK ("unit_label" <> '' AND "unit_label" = trim("unit_label")),
	"unit_multiplier"	REAL NOT NULL DEFAULT 1 CHECK ("unit_multiplier" > 0),
	"unit_type"	TEXT NOT NULL CHECK ("unit_type" IN ('quantity', 'concentration', 'temperature', 'molecular_weight')),
	"unit"	INTEGER CHECK ("unit" <> "unit_id"),
	PRIMARY KEY("unit_id"),
	FOREIGN KEY("unit") REFERENCES "unit"("unit_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "permission" (
	"person"	INTEGER NOT NULL,
	"permission_name"	TEXT NOT NULL CHECK ("permission_name" IN ('r', 'w')),
	"permission_item"	TEXT NOT NULL CHECK ("permission_item" IN ('products', 'rproducts', 'storages')),
	"permission_entity"	INTEGER,
	-- r or w on the storages of an entity, w on the products, r on the
	-- restricted products: products do not belong to an entity.
	CHECK (("permission_item" = 'storages' AND "permission_entity" IS NOT NULL)
		OR ("permission_item" = 'products' AND "permission_name" = 'w' AND "permission_entity" IS NULL)
		OR ("permission_item" = 'rproducts' AND "permission_name" = 'r' AND "permission_entity" IS NULL)),
	FOREIGN KEY("person") REFERENCES "person"("person_id") ON DELETE CASCADE,
	FOREIGN KEY("permission_entity") REFERENCES "entity"("entity_id") ON DELETE CASCADE
) STRICT;

-- admins: they can do everything, and have no permission
CREATE TABLE IF NOT EXISTS "admin" (
	"admin_person_id"	INTEGER NOT NULL,
	PRIMARY KEY("admin_person_id"),
	FOREIGN KEY("admin_person_id") REFERENCES "person"("person_id") ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS "entity" (
	"entity_id"	INTEGER,
	"entity_name"	TEXT NOT NULL UNIQUE CHECK ("entity_name" <> '' AND "entity_name" = trim("entity_name")),
	"entity_description"	TEXT CHECK ("entity_description" IS NULL OR ("entity_description" <> '' AND "entity_description" = trim("entity_description"))),
	PRIMARY KEY("entity_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "person" (
	"person_id"	INTEGER,
	-- Trimmed and lowercased, as chimitheque_types saves it.
	"person_email"	TEXT NOT NULL UNIQUE CHECK ("person_email" <> '' AND "person_email" = lower(trim("person_email"))),
	PRIMARY KEY("person_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "product" (
	"product_id"	INTEGER,
	"product_type"	TEXT NOT NULL CHECK ("product_type" IN ('chem', 'bio', 'cons')),
	"product_inchi"	TEXT CHECK ("product_inchi" IS NULL OR ("product_inchi" <> '' AND "product_inchi" = trim("product_inchi") AND "product_inchi" REGEXP '^InChI=1[S]?/[A-Z0-9.+-]+(/c[0-9xX*(),-]+)?(/h[0-9hH,+-]+)?.*$')),
	"product_inchikey"	TEXT CHECK ("product_inchikey" IS NULL OR ("product_inchikey" <> '' AND "product_inchikey" = trim("product_inchikey") AND "product_inchikey" REGEXP '^[A-Z]{14}-[A-Z]{8}[SN]A-[A-Z]$')),
	"product_canonical_smiles"	TEXT CHECK ("product_canonical_smiles" IS NULL OR ("product_canonical_smiles" <> '' AND "product_canonical_smiles" = trim("product_canonical_smiles"))),
	"product_specificity"	TEXT CHECK ("product_specificity" IS NULL OR ("product_specificity" <> '' AND "product_specificity" = trim("product_specificity"))),
	"product_msds"	TEXT CHECK ("product_msds" IS NULL OR ("product_msds" <> '' AND "product_msds" = trim("product_msds"))),
	"product_restricted"	INTEGER NOT NULL DEFAULT 0 CHECK ("product_restricted" IN (0, 1)),
	"product_radioactive"	INTEGER NOT NULL DEFAULT 0 CHECK ("product_radioactive" IN (0, 1)),
	"product_threed_formula"	TEXT CHECK ("product_threed_formula" IS NULL OR ("product_threed_formula" <> '' AND "product_threed_formula" = trim("product_threed_formula"))),
	"product_twod_formula"	TEXT CHECK ("product_twod_formula" IS NULL OR ("product_twod_formula" <> '' AND "product_twod_formula" = trim("product_twod_formula"))),
	"product_disposal_comment"	TEXT CHECK ("product_disposal_comment" IS NULL OR ("product_disposal_comment" <> '' AND "product_disposal_comment" = trim("product_disposal_comment"))),
	"product_remark"	TEXT CHECK ("product_remark" IS NULL OR ("product_remark" <> '' AND "product_remark" = trim("product_remark"))),
	"product_sheet"	TEXT CHECK ("product_sheet" IS NULL OR ("product_sheet" <> '' AND "product_sheet" = trim("product_sheet"))),
	"product_concentration"	REAL CHECK ("product_concentration" >= 0),
	"product_temperature"	REAL,
	"product_molecular_weight"	REAL CHECK ("product_molecular_weight" > 0),
	"cas_number"	INTEGER,
	"ce_number"	INTEGER,
	"person"	INTEGER NOT NULL DEFAULT 1,
	"empirical_formula"	INTEGER,
	"linear_formula"	INTEGER,
	"physical_state"	INTEGER,
	"signal_word"	INTEGER,
	"name"	INTEGER NOT NULL,
	"producer_ref"	INTEGER,
	"unit_molecular_weight"	INTEGER,
	"unit_temperature"	INTEGER,
	"unit_concentration"	INTEGER,
	"category"	INTEGER,
	"product_number_per_carton"	INTEGER CHECK ("product_number_per_carton" > 0),
	"product_number_per_bag"	INTEGER CHECK ("product_number_per_bag" > 0),
	-- Biological products and consumables need a producer reference.
	CHECK ("product_type" = 'chem' OR "producer_ref" IS NOT NULL),
	-- A value needs its unit.
	CHECK ("product_molecular_weight" IS NULL OR "unit_molecular_weight" IS NOT NULL),
	CHECK ("product_temperature" IS NULL OR "unit_temperature" IS NOT NULL),
	CHECK ("product_concentration" IS NULL OR "unit_concentration" IS NOT NULL),
	PRIMARY KEY("product_id"),
	FOREIGN KEY("cas_number") REFERENCES "cas_number"("cas_number_id"),
	FOREIGN KEY("category") REFERENCES "category"("category_id"),
	FOREIGN KEY("ce_number") REFERENCES "ce_number"("ce_number_id"),
	FOREIGN KEY("empirical_formula") REFERENCES "empirical_formula"("empirical_formula_id"),
	FOREIGN KEY("linear_formula") REFERENCES "linear_formula"("linear_formula_id"),
	FOREIGN KEY("name") REFERENCES "name"("name_id"),
	FOREIGN KEY("person") REFERENCES "person"("person_id") ON DELETE SET DEFAULT,
	FOREIGN KEY("physical_state") REFERENCES "physical_state"("physical_state_id"),
	FOREIGN KEY("producer_ref") REFERENCES "producer_ref"("producer_ref_id"),
	FOREIGN KEY("signal_word") REFERENCES "signal_word"("signal_word_id"),
	FOREIGN KEY("unit_molecular_weight") REFERENCES "unit"("unit_id"),
	FOREIGN KEY("unit_temperature") REFERENCES "unit"("unit_id"),
	FOREIGN KEY("unit_concentration") REFERENCES "unit"("unit_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "store_location" (
	"store_location_id"	INTEGER,
	"store_location_name"	TEXT NOT NULL CHECK ("store_location_name" <> '' AND "store_location_name" = trim("store_location_name")),
	"store_location_color"	TEXT CHECK ("store_location_color" IS NULL OR ("store_location_color" <> '' AND "store_location_color" = trim("store_location_color") AND "store_location_color" REGEXP '^#[0-9A-Fa-f]{6}$')),
	"store_location_can_store"	INTEGER NOT NULL DEFAULT 0 CHECK ("store_location_can_store" IN (0, 1)),
	"store_location_full_path"	TEXT,
	"entity"	INTEGER NOT NULL,
	"store_location"	INTEGER CHECK ("store_location" <> "store_location_id"),
	PRIMARY KEY("store_location_id"),
	FOREIGN KEY("entity") REFERENCES "entity"("entity_id"),
	FOREIGN KEY("store_location") REFERENCES "store_location"("store_location_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "storage" (
	"storage_id"	INTEGER,
	"storage_creation_date"	INTEGER NOT NULL DEFAULT (unixepoch()),
	"storage_modification_date"	INTEGER NOT NULL DEFAULT (unixepoch()),
	"storage_entry_date"	INTEGER,
	"storage_exit_date"	INTEGER,
	"storage_opening_date"	INTEGER,
	"storage_expiration_date"	INTEGER,
	"storage_quantity"	REAL CHECK ("storage_quantity" >= 0),
	"storage_barecode"	TEXT CHECK ("storage_barecode" IS NULL OR ("storage_barecode" <> '' AND "storage_barecode" = trim("storage_barecode"))),
	"storage_comment"	TEXT CHECK ("storage_comment" IS NULL OR ("storage_comment" <> '' AND "storage_comment" = trim("storage_comment"))),
	"storage_reference"	TEXT CHECK ("storage_reference" IS NULL OR ("storage_reference" <> '' AND "storage_reference" = trim("storage_reference"))),
	"storage_batch_number"	TEXT CHECK ("storage_batch_number" IS NULL OR ("storage_batch_number" <> '' AND "storage_batch_number" = trim("storage_batch_number"))),
	"storage_to_destroy"	INTEGER NOT NULL DEFAULT 0 CHECK ("storage_to_destroy" IN (0, 1)),
	"storage_archive"	INTEGER NOT NULL DEFAULT 0 CHECK ("storage_archive" IN (0, 1)),
	"storage_qrcode"	BLOB,
	"storage_concentration"	REAL CHECK ("storage_concentration" >= 0),
	"storage_number_of_bag"	INTEGER CHECK ("storage_number_of_bag" > 0),
	"storage_number_of_carton"	INTEGER CHECK ("storage_number_of_carton" > 0),
	"person"	INTEGER NOT NULL DEFAULT 1,
	"product"	INTEGER NOT NULL,
	"store_location"	INTEGER NOT NULL,
	"unit_concentration"	INTEGER,
	"unit_quantity"	INTEGER,
	"supplier"	INTEGER,
	"storage"	INTEGER CHECK ("storage" <> "storage_id"),
	PRIMARY KEY("storage_id"),
	CHECK ("storage_exit_date" >= "storage_entry_date"),
	CHECK ("storage_expiration_date" >= "storage_entry_date"),
	CHECK ("storage_opening_date" >= "storage_entry_date"),
	-- A value needs its unit.
	CHECK ("storage_quantity" IS NULL OR "unit_quantity" IS NOT NULL),
	CHECK ("storage_concentration" IS NULL OR "unit_concentration" IS NOT NULL),
	FOREIGN KEY("person") REFERENCES "person"("person_id") ON DELETE SET DEFAULT,
	FOREIGN KEY("product") REFERENCES "product"("product_id"),
	FOREIGN KEY("storage") REFERENCES "storage"("storage_id") ON DELETE CASCADE,
	FOREIGN KEY("store_location") REFERENCES "store_location"("store_location_id"),
	FOREIGN KEY("supplier") REFERENCES "supplier"("supplier_id"),
	FOREIGN KEY("unit_concentration") REFERENCES "unit"("unit_id"),
	FOREIGN KEY("unit_quantity") REFERENCES "unit"("unit_id")
) STRICT;

CREATE TABLE IF NOT EXISTS "productclassesofcompounds" (
	"productclassesofcompounds_product_id"	INTEGER NOT NULL,
	"productclassesofcompounds_class_of_compound_id"	INTEGER NOT NULL,
	PRIMARY KEY("productclassesofcompounds_product_id","productclassesofcompounds_class_of_compound_id"),
	FOREIGN KEY("productclassesofcompounds_class_of_compound_id") REFERENCES "class_of_compound"("class_of_compound_id") ON DELETE CASCADE,
	FOREIGN KEY("productclassesofcompounds_product_id") REFERENCES "product"("product_id") ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS "producthazardstatements" (
	"producthazardstatements_product_id"	INTEGER NOT NULL,
	"producthazardstatements_hazard_statement_id"	INTEGER NOT NULL,
	PRIMARY KEY("producthazardstatements_product_id","producthazardstatements_hazard_statement_id"),
	FOREIGN KEY("producthazardstatements_hazard_statement_id") REFERENCES "hazard_statement"("hazard_statement_id") ON DELETE CASCADE,
	FOREIGN KEY("producthazardstatements_product_id") REFERENCES "product"("product_id") ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS "productprecautionarystatements" (
	"productprecautionarystatements_product_id"	INTEGER NOT NULL,
	"productprecautionarystatements_precautionary_statement_id"	INTEGER NOT NULL,
	PRIMARY KEY("productprecautionarystatements_product_id","productprecautionarystatements_precautionary_statement_id"),
	FOREIGN KEY("productprecautionarystatements_precautionary_statement_id") REFERENCES "precautionary_statement"("precautionary_statement_id") ON DELETE CASCADE,
	FOREIGN KEY("productprecautionarystatements_product_id") REFERENCES "product"("product_id") ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS "productsupplierrefs" (
	"productsupplierrefs_product_id"	INTEGER NOT NULL,
	"productsupplierrefs_supplier_ref_id"	INTEGER NOT NULL,
	PRIMARY KEY("productsupplierrefs_product_id","productsupplierrefs_supplier_ref_id"),
	FOREIGN KEY("productsupplierrefs_product_id") REFERENCES "product"("product_id") ON DELETE CASCADE,
	FOREIGN KEY("productsupplierrefs_supplier_ref_id") REFERENCES "supplier_ref"("supplier_ref_id") ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS "productsymbols" (
	"productsymbols_product_id"	INTEGER NOT NULL,
	"productsymbols_symbol_id"	INTEGER NOT NULL,
	PRIMARY KEY("productsymbols_product_id","productsymbols_symbol_id"),
	FOREIGN KEY("productsymbols_product_id") REFERENCES "product"("product_id") ON DELETE CASCADE,
	FOREIGN KEY("productsymbols_symbol_id") REFERENCES "symbol"("symbol_id") ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS "productsynonyms" (
	"productsynonyms_product_id"	INTEGER NOT NULL,
	"productsynonyms_name_id"	INTEGER NOT NULL,
	PRIMARY KEY("productsynonyms_product_id","productsynonyms_name_id"),
	FOREIGN KEY("productsynonyms_name_id") REFERENCES "name"("name_id") ON DELETE CASCADE,
	FOREIGN KEY("productsynonyms_product_id") REFERENCES "product"("product_id") ON DELETE CASCADE
) STRICT;

CREATE TABLE IF NOT EXISTS "producttags" (
	"producttags_product_id"	INTEGER NOT NULL,
	"producttags_tag_id"	INTEGER NOT NULL,
	PRIMARY KEY("producttags_product_id","producttags_tag_id"),
	FOREIGN KEY("producttags_product_id") REFERENCES "product"("product_id") ON DELETE CASCADE,
	FOREIGN KEY("producttags_tag_id") REFERENCES "tag"("tag_id") ON DELETE CASCADE
) STRICT;

-- entities managers
CREATE TABLE IF NOT EXISTS "entitypeople" (
	"entitypeople_entity_id"	INTEGER NOT NULL,
	"entitypeople_person_id"	INTEGER NOT NULL,
	PRIMARY KEY("entitypeople_entity_id","entitypeople_person_id"),
	FOREIGN KEY("entitypeople_entity_id") REFERENCES "entity"("entity_id") ON DELETE CASCADE,
	FOREIGN KEY("entitypeople_person_id") REFERENCES "person"("person_id") ON DELETE CASCADE
) STRICT;

-- entities person belongs to
CREATE TABLE IF NOT EXISTS "personentities" (
	"personentities_person_id"	INTEGER NOT NULL,
	"personentities_entity_id"	INTEGER NOT NULL,
	PRIMARY KEY("personentities_person_id","personentities_entity_id"),
	-- No ON DELETE CASCADE: an entity can not be deleted while it has members.
	FOREIGN KEY("personentities_entity_id") REFERENCES "entity"("entity_id"),
	FOREIGN KEY("personentities_person_id") REFERENCES "person"("person_id") ON DELETE CASCADE
) STRICT;



-- Indexes.
-- UNIQUE columns and PRIMARY KEYs already have an index (including the first
-- columns of a composite key), so they are not indexed again here.
-- create_tables runs at each startup: every statement must be idempotent.

-- The storage is UNIQUE: this index covers the person.
CREATE INDEX IF NOT EXISTS idx_borrowing ON borrowing (person, storage);
CREATE INDEX IF NOT EXISTS idx_borrowing_borrower ON borrowing (borrower);

-- bookmarks: the UNIQUE constraint covers (person, product)
CREATE INDEX IF NOT EXISTS idx_bookmark_product ON bookmark (product);

-- products one to one
CREATE INDEX IF NOT EXISTS idx_product_cas_number ON product (cas_number);
CREATE INDEX IF NOT EXISTS idx_product_ce_number ON product (ce_number);
CREATE INDEX IF NOT EXISTS idx_product_empirical_formula ON product (empirical_formula);
CREATE INDEX IF NOT EXISTS idx_product_linear_formula ON product (linear_formula);
CREATE INDEX IF NOT EXISTS idx_product_name ON product (name);
CREATE INDEX IF NOT EXISTS idx_product_person ON product (person);
CREATE INDEX IF NOT EXISTS idx_product_category ON product (category);
CREATE INDEX IF NOT EXISTS idx_product_producer_ref ON product (producer_ref);
CREATE INDEX IF NOT EXISTS idx_product_signal_word ON product (signal_word);
CREATE INDEX IF NOT EXISTS idx_product_unit_temperature ON product (unit_temperature);
CREATE INDEX IF NOT EXISTS idx_product_unit_molecular_weight ON product (unit_molecular_weight);
CREATE INDEX IF NOT EXISTS idx_product_unit_concentration ON product (unit_concentration);
CREATE INDEX IF NOT EXISTS idx_product_physical_state ON product (physical_state);

-- products one to many: the primary key covers (product, item), these cover (item, product)
CREATE INDEX IF NOT EXISTS idx_producttags_tag_reverse ON producttags (producttags_tag_id, producttags_product_id);
CREATE INDEX IF NOT EXISTS idx_productsynonyms_name_reverse ON productsynonyms (productsynonyms_name_id, productsynonyms_product_id);
CREATE INDEX IF NOT EXISTS idx_productsymbols_symbol_reverse ON productsymbols (productsymbols_symbol_id, productsymbols_product_id);
CREATE INDEX IF NOT EXISTS idx_productsupplierrefs_supplier_ref_reverse ON productsupplierrefs (productsupplierrefs_supplier_ref_id, productsupplierrefs_product_id);
CREATE INDEX IF NOT EXISTS idx_producthazardstatements_hazard ON producthazardstatements (producthazardstatements_hazard_statement_id, producthazardstatements_product_id);
CREATE INDEX IF NOT EXISTS idx_productprecautionarystatements_precautionary ON productprecautionarystatements (productprecautionarystatements_precautionary_statement_id, productprecautionarystatements_product_id);
CREATE INDEX IF NOT EXISTS idx_productclassesofcompounds_coc ON productclassesofcompounds (productclassesofcompounds_class_of_compound_id, productclassesofcompounds_product_id);

-- permissions
-- One row per (person, item, entity): w includes r. A NULL entity (the
-- products) counts as one value, which a plain UNIQUE constraint would not do.
-- It covers the permissions of a person on an item too.
CREATE UNIQUE INDEX IF NOT EXISTS idx_permission_unique ON permission (person, permission_item, IFNULL(permission_entity, -1));
CREATE INDEX IF NOT EXISTS idx_permission_entity ON permission (permission_entity);

-- store locations
CREATE INDEX IF NOT EXISTS idx_store_location_name ON store_location (store_location_name);
CREATE INDEX IF NOT EXISTS idx_store_location_entity ON store_location (entity);
CREATE INDEX IF NOT EXISTS idx_store_location_parent ON store_location (store_location);

-- entities: the primary keys cover (entity, person) and (person, entity)
CREATE INDEX IF NOT EXISTS idx_entitypeople_person ON entitypeople (entitypeople_person_id);
CREATE INDEX IF NOT EXISTS idx_personentities_entity ON personentities (personentities_entity_id);

-- storages
CREATE INDEX IF NOT EXISTS idx_storage ON storage (product);
CREATE INDEX IF NOT EXISTS idx_storage_person ON storage (person);
CREATE INDEX IF NOT EXISTS idx_storage_supplier ON storage (supplier);
-- The history rows of a storage (storage = ?). Only the history rows are
-- indexed: indexing the current storages too (storage IS NULL), SQLite may use
-- this index for them instead of a more selective one, e.g. the product, and
-- read all the current storages. The DROP replaces the former full index in
-- the existing databases.
DROP INDEX IF EXISTS idx_storage_storage;
CREATE INDEX IF NOT EXISTS idx_storage_storage_history ON storage (storage) WHERE storage IS NOT NULL;
-- The current storages of a store location (storage IS NULL), read from the
-- index only.
CREATE INDEX IF NOT EXISTS idx_storage_store_location_storage ON storage (store_location, storage);

-- The former indexes, dropped in the existing databases: the ones covered by
-- another index (idx_storage_store_location by
-- idx_storage_store_location_storage, idx_permission_fast by
-- idx_permission_unique), and the ones of a column with a few values
-- (idx_permission_item, idx_permission_name, idx_product_type), which SQLite
-- may use instead of a more selective one.
DROP INDEX IF EXISTS idx_storage_store_location;
DROP INDEX IF EXISTS idx_permission_fast;
DROP INDEX IF EXISTS idx_permission_item;
DROP INDEX IF EXISTS idx_permission_name;
DROP INDEX IF EXISTS idx_product_type;

-- A new storage, or a storage moved, must be in a store location that can
-- store: a store location that can not store any more keeps its storages. The
-- history rows (earlier versions, with a storage) are not checked.
CREATE TRIGGER IF NOT EXISTS storage_store_location_can_store_insert
BEFORE INSERT ON storage
WHEN NEW.storage IS NULL
	AND (SELECT store_location_can_store FROM store_location WHERE store_location_id = NEW.store_location) = 0
BEGIN
	SELECT RAISE(ABORT, 'the store location can not store');
END;

CREATE TRIGGER IF NOT EXISTS storage_store_location_can_store_update
BEFORE UPDATE OF store_location ON storage
WHEN NEW.store_location IS NOT OLD.store_location
	AND (SELECT store_location_can_store FROM store_location WHERE store_location_id = NEW.store_location) = 0
BEGIN
	SELECT RAISE(ABORT, 'the store location can not store');
END;

-- The rules below are checked by chimitheque_types and the chimitheque_back
-- handlers, and enforced by migration.sql for the data of the previous version.
-- The unit types, a rule of chimitheque_types, are reported by sanitize too.

-- A unit of a storage or a product has the type of its value. A missing unit
-- is left to the foreign keys.
CREATE TRIGGER IF NOT EXISTS storage_unit_types_insert
BEFORE INSERT ON storage
BEGIN
	SELECT RAISE(ABORT, 'unit_quantity must be a quantity unit')
	WHERE (SELECT unit_type FROM unit WHERE unit_id = NEW.unit_quantity) <> 'quantity';
	SELECT RAISE(ABORT, 'unit_concentration must be a concentration unit')
	WHERE (SELECT unit_type FROM unit WHERE unit_id = NEW.unit_concentration) <> 'concentration';
END;

CREATE TRIGGER IF NOT EXISTS storage_unit_types_update
BEFORE UPDATE OF unit_quantity, unit_concentration ON storage
BEGIN
	SELECT RAISE(ABORT, 'unit_quantity must be a quantity unit')
	WHERE (SELECT unit_type FROM unit WHERE unit_id = NEW.unit_quantity) <> 'quantity';
	SELECT RAISE(ABORT, 'unit_concentration must be a concentration unit')
	WHERE (SELECT unit_type FROM unit WHERE unit_id = NEW.unit_concentration) <> 'concentration';
END;

CREATE TRIGGER IF NOT EXISTS product_unit_types_insert
BEFORE INSERT ON product
BEGIN
	SELECT RAISE(ABORT, 'unit_molecular_weight must be a molecular weight unit')
	WHERE (SELECT unit_type FROM unit WHERE unit_id = NEW.unit_molecular_weight) <> 'molecular_weight';
	SELECT RAISE(ABORT, 'unit_temperature must be a temperature unit')
	WHERE (SELECT unit_type FROM unit WHERE unit_id = NEW.unit_temperature) <> 'temperature';
	SELECT RAISE(ABORT, 'unit_concentration must be a concentration unit')
	WHERE (SELECT unit_type FROM unit WHERE unit_id = NEW.unit_concentration) <> 'concentration';
END;

CREATE TRIGGER IF NOT EXISTS product_unit_types_update
BEFORE UPDATE OF unit_molecular_weight, unit_temperature, unit_concentration ON product
BEGIN
	SELECT RAISE(ABORT, 'unit_molecular_weight must be a molecular weight unit')
	WHERE (SELECT unit_type FROM unit WHERE unit_id = NEW.unit_molecular_weight) <> 'molecular_weight';
	SELECT RAISE(ABORT, 'unit_temperature must be a temperature unit')
	WHERE (SELECT unit_type FROM unit WHERE unit_id = NEW.unit_temperature) <> 'temperature';
	SELECT RAISE(ABORT, 'unit_concentration must be a concentration unit')
	WHERE (SELECT unit_type FROM unit WHERE unit_id = NEW.unit_concentration) <> 'concentration';
END;

-- The ancestors of each store location. A trigger can not hold a WITH clause:
-- the triggers below read this view.
CREATE VIEW IF NOT EXISTS store_location_ancestor (store_location_id, ancestor_id) AS
WITH RECURSIVE ancestor (store_location_id, ancestor_id) AS (
	SELECT store_location_id, store_location FROM store_location
	WHERE store_location IS NOT NULL
	UNION
	SELECT ancestor.store_location_id, store_location.store_location FROM ancestor
	JOIN store_location ON store_location.store_location_id = ancestor.ancestor_id
	WHERE store_location.store_location IS NOT NULL
)
SELECT store_location_id, ancestor_id FROM ancestor;

-- A store location stays in its entity, is in the entity of its parent, and
-- not inside itself. A missing parent is left to the foreign keys.
CREATE TRIGGER IF NOT EXISTS store_location_parent_insert
BEFORE INSERT ON store_location
WHEN NEW.store_location IS NOT NULL
BEGIN
	SELECT RAISE(ABORT, 'the parent store location must be in the same entity')
	WHERE (SELECT entity FROM store_location WHERE store_location_id = NEW.store_location) <> NEW.entity;
	SELECT RAISE(ABORT, 'the parent store location is inside this store location')
	WHERE EXISTS (SELECT 1 FROM store_location_ancestor
		WHERE store_location_id = NEW.store_location AND ancestor_id = NEW.store_location_id);
END;

CREATE TRIGGER IF NOT EXISTS store_location_parent_update
BEFORE UPDATE OF store_location, entity ON store_location
BEGIN
	SELECT RAISE(ABORT, 'a store location can not be moved to another entity')
	WHERE NEW.entity IS NOT OLD.entity;
	SELECT RAISE(ABORT, 'the parent store location must be in the same entity')
	WHERE (SELECT entity FROM store_location WHERE store_location_id = NEW.store_location) <> NEW.entity;
	SELECT RAISE(ABORT, 'the parent store location is inside this store location')
	WHERE EXISTS (SELECT 1 FROM store_location_ancestor
		WHERE store_location_id = NEW.store_location AND ancestor_id = NEW.store_location_id);
END;

-- A history row, an earlier version of a storage, belongs to a current
-- storage: a history row has no history row, and is not borrowed.
CREATE TRIGGER IF NOT EXISTS storage_history_insert
BEFORE INSERT ON storage
WHEN NEW.storage IS NOT NULL
BEGIN
	SELECT RAISE(ABORT, 'a storage history row belongs to a current storage')
	WHERE (SELECT storage FROM storage WHERE storage_id = NEW.storage) IS NOT NULL;
END;

CREATE TRIGGER IF NOT EXISTS storage_history_update
BEFORE UPDATE OF storage ON storage
WHEN NEW.storage IS NOT NULL
BEGIN
	SELECT RAISE(ABORT, 'a storage history row belongs to a current storage')
	WHERE (SELECT storage FROM storage WHERE storage_id = NEW.storage) IS NOT NULL;
	SELECT RAISE(ABORT, 'a storage with history rows can not be a history row')
	WHERE EXISTS (SELECT 1 FROM storage WHERE storage = NEW.storage_id);
	SELECT RAISE(ABORT, 'a storage history row can not be borrowed')
	WHERE EXISTS (SELECT 1 FROM borrowing WHERE storage = NEW.storage_id);
END;

-- A storage is lent as it is now, not an earlier version, nor once archived,
-- to a person of its entity (a member, or an admin). These are the rules of
-- the lending: a borrowed storage can be archived or moved after, and its
-- borrower leave the entity. A missing storage or store location is left to
-- the foreign keys.
CREATE TRIGGER IF NOT EXISTS borrowing_storage_insert
BEFORE INSERT ON borrowing
BEGIN
	SELECT RAISE(ABORT, 'a storage history row can not be borrowed')
	WHERE (SELECT storage FROM storage WHERE storage_id = NEW.storage) IS NOT NULL;
	SELECT RAISE(ABORT, 'an archived storage can not be borrowed')
	WHERE (SELECT storage_archive FROM storage WHERE storage_id = NEW.storage) = 1;
	SELECT RAISE(ABORT, 'the borrower is not a person of the entity of the storage')
	WHERE NOT EXISTS (SELECT 1 FROM admin WHERE admin_person_id = NEW.borrower)
		AND NOT EXISTS (SELECT 1 FROM personentities
			WHERE personentities_person_id = NEW.borrower
				AND personentities_entity_id = (SELECT store_location.entity FROM storage
					JOIN store_location ON store_location.store_location_id = storage.store_location
					WHERE storage.storage_id = NEW.storage))
		AND EXISTS (SELECT 1 FROM storage
			JOIN store_location ON store_location.store_location_id = storage.store_location
			WHERE storage.storage_id = NEW.storage);
END;

CREATE TRIGGER IF NOT EXISTS borrowing_storage_update
BEFORE UPDATE OF storage, borrower ON borrowing
BEGIN
	SELECT RAISE(ABORT, 'a storage history row can not be borrowed')
	WHERE (SELECT storage FROM storage WHERE storage_id = NEW.storage) IS NOT NULL;
	SELECT RAISE(ABORT, 'an archived storage can not be borrowed')
	WHERE (SELECT storage_archive FROM storage WHERE storage_id = NEW.storage) = 1;
	SELECT RAISE(ABORT, 'the borrower is not a person of the entity of the storage')
	WHERE NOT EXISTS (SELECT 1 FROM admin WHERE admin_person_id = NEW.borrower)
		AND NOT EXISTS (SELECT 1 FROM personentities
			WHERE personentities_person_id = NEW.borrower
				AND personentities_entity_id = (SELECT store_location.entity FROM storage
					JOIN store_location ON store_location.store_location_id = storage.store_location
					WHERE storage.storage_id = NEW.storage))
		AND EXISTS (SELECT 1 FROM storage
			JOIN store_location ON store_location.store_location_id = storage.store_location
			WHERE storage.storage_id = NEW.storage);
END;

-- The roles of the people: an admin has no entity, manages no entity and has
-- no permission, and can not be deleted; a manager is a member of the entities
-- they manage, and only has storages permissions, on the entities they do not
-- manage; a person has no permission outside their entities. The rows deleted
-- with their person (ON DELETE CASCADE) are not checked.
CREATE TRIGGER IF NOT EXISTS admin_insert
BEFORE INSERT ON admin
BEGIN
	SELECT RAISE(ABORT, 'an admin has no entity: their rights come from their role')
	WHERE EXISTS (SELECT 1 FROM personentities WHERE personentities_person_id = NEW.admin_person_id);
	SELECT RAISE(ABORT, 'an admin can not be the manager of an entity')
	WHERE EXISTS (SELECT 1 FROM entitypeople WHERE entitypeople_person_id = NEW.admin_person_id);
	SELECT RAISE(ABORT, 'an admin has no permission: their rights come from their role')
	WHERE EXISTS (SELECT 1 FROM permission WHERE person = NEW.admin_person_id);
END;

CREATE TRIGGER IF NOT EXISTS admin_update
BEFORE UPDATE ON admin
BEGIN
	SELECT RAISE(ABORT, 'an admin has no entity: their rights come from their role')
	WHERE EXISTS (SELECT 1 FROM personentities WHERE personentities_person_id = NEW.admin_person_id);
	SELECT RAISE(ABORT, 'an admin can not be the manager of an entity')
	WHERE EXISTS (SELECT 1 FROM entitypeople WHERE entitypeople_person_id = NEW.admin_person_id);
	SELECT RAISE(ABORT, 'an admin has no permission: their rights come from their role')
	WHERE EXISTS (SELECT 1 FROM permission WHERE person = NEW.admin_person_id);
END;

CREATE TRIGGER IF NOT EXISTS person_admin_delete
BEFORE DELETE ON person
BEGIN
	SELECT RAISE(ABORT, 'an admin can not be deleted')
	WHERE EXISTS (SELECT 1 FROM admin WHERE admin_person_id = OLD.person_id);
END;

CREATE TRIGGER IF NOT EXISTS personentities_insert
BEFORE INSERT ON personentities
BEGIN
	SELECT RAISE(ABORT, 'an admin has no entity: their rights come from their role')
	WHERE EXISTS (SELECT 1 FROM admin WHERE admin_person_id = NEW.personentities_person_id);
END;

CREATE TRIGGER IF NOT EXISTS personentities_update
BEFORE UPDATE ON personentities
BEGIN
	SELECT RAISE(ABORT, 'an admin has no entity: their rights come from their role')
	WHERE EXISTS (SELECT 1 FROM admin WHERE admin_person_id = NEW.personentities_person_id);
	SELECT RAISE(ABORT, 'a manager is a member of the entities they manage')
	WHERE EXISTS (SELECT 1 FROM entitypeople
		WHERE entitypeople_person_id = OLD.personentities_person_id
			AND entitypeople_entity_id = OLD.personentities_entity_id);
	SELECT RAISE(ABORT, 'a person has no permission outside their entities')
	WHERE EXISTS (SELECT 1 FROM permission
		WHERE person = OLD.personentities_person_id
			AND (permission_entity = OLD.personentities_entity_id
				OR (permission_entity IS NULL AND NOT EXISTS (SELECT 1 FROM personentities
					WHERE personentities_person_id = OLD.personentities_person_id
						AND personentities_entity_id <> OLD.personentities_entity_id))));
END;

CREATE TRIGGER IF NOT EXISTS personentities_delete
BEFORE DELETE ON personentities
WHEN EXISTS (SELECT 1 FROM person WHERE person_id = OLD.personentities_person_id)
BEGIN
	SELECT RAISE(ABORT, 'a manager is a member of the entities they manage')
	WHERE EXISTS (SELECT 1 FROM entitypeople
		WHERE entitypeople_person_id = OLD.personentities_person_id
			AND entitypeople_entity_id = OLD.personentities_entity_id);
	SELECT RAISE(ABORT, 'a person has no permission outside their entities')
	WHERE EXISTS (SELECT 1 FROM permission
		WHERE person = OLD.personentities_person_id
			AND (permission_entity = OLD.personentities_entity_id
				OR (permission_entity IS NULL AND NOT EXISTS (SELECT 1 FROM personentities
					WHERE personentities_person_id = OLD.personentities_person_id
						AND personentities_entity_id <> OLD.personentities_entity_id))));
END;

CREATE TRIGGER IF NOT EXISTS entitypeople_insert
BEFORE INSERT ON entitypeople
BEGIN
	SELECT RAISE(ABORT, 'an admin can not be the manager of an entity')
	WHERE EXISTS (SELECT 1 FROM admin WHERE admin_person_id = NEW.entitypeople_person_id);
	SELECT RAISE(ABORT, 'a manager is a member of the entities they manage')
	WHERE NOT EXISTS (SELECT 1 FROM personentities
		WHERE personentities_person_id = NEW.entitypeople_person_id
			AND personentities_entity_id = NEW.entitypeople_entity_id);
	SELECT RAISE(ABORT, 'a manager only has storages permissions, on the entities they do not manage')
	WHERE EXISTS (SELECT 1 FROM permission
		WHERE person = NEW.entitypeople_person_id
			AND (permission_entity IS NULL OR permission_entity = NEW.entitypeople_entity_id));
END;

CREATE TRIGGER IF NOT EXISTS entitypeople_update
BEFORE UPDATE ON entitypeople
BEGIN
	SELECT RAISE(ABORT, 'an admin can not be the manager of an entity')
	WHERE EXISTS (SELECT 1 FROM admin WHERE admin_person_id = NEW.entitypeople_person_id);
	SELECT RAISE(ABORT, 'a manager is a member of the entities they manage')
	WHERE NOT EXISTS (SELECT 1 FROM personentities
		WHERE personentities_person_id = NEW.entitypeople_person_id
			AND personentities_entity_id = NEW.entitypeople_entity_id);
	SELECT RAISE(ABORT, 'a manager only has storages permissions, on the entities they do not manage')
	WHERE EXISTS (SELECT 1 FROM permission
		WHERE person = NEW.entitypeople_person_id
			AND (permission_entity IS NULL OR permission_entity = NEW.entitypeople_entity_id));
END;

CREATE TRIGGER IF NOT EXISTS permission_insert
BEFORE INSERT ON permission
BEGIN
	SELECT RAISE(ABORT, 'an admin has no permission: their rights come from their role')
	WHERE EXISTS (SELECT 1 FROM admin WHERE admin_person_id = NEW.person);
	SELECT RAISE(ABORT, 'a manager only has storages permissions, on the entities they do not manage')
	WHERE EXISTS (SELECT 1 FROM entitypeople
		WHERE entitypeople_person_id = NEW.person
			AND (NEW.permission_entity IS NULL OR entitypeople_entity_id = NEW.permission_entity));
	SELECT RAISE(ABORT, 'a person has no permission outside their entities')
	WHERE NOT EXISTS (SELECT 1 FROM personentities
		WHERE personentities_person_id = NEW.person
			AND (NEW.permission_entity IS NULL OR personentities_entity_id = NEW.permission_entity));
END;

CREATE TRIGGER IF NOT EXISTS permission_update
BEFORE UPDATE ON permission
BEGIN
	SELECT RAISE(ABORT, 'an admin has no permission: their rights come from their role')
	WHERE EXISTS (SELECT 1 FROM admin WHERE admin_person_id = NEW.person);
	SELECT RAISE(ABORT, 'a manager only has storages permissions, on the entities they do not manage')
	WHERE EXISTS (SELECT 1 FROM entitypeople
		WHERE entitypeople_person_id = NEW.person
			AND (NEW.permission_entity IS NULL OR entitypeople_entity_id = NEW.permission_entity));
	SELECT RAISE(ABORT, 'a person has no permission outside their entities')
	WHERE NOT EXISTS (SELECT 1 FROM personentities
		WHERE personentities_person_id = NEW.person
			AND (NEW.permission_entity IS NULL OR personentities_entity_id = NEW.permission_entity));
END;

COMMIT;
