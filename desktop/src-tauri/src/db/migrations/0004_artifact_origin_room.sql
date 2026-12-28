-- Thread avulsa que criou o artefato: os pedidos feitos nele voltam para ela.
ALTER TABLE artifact_documents ADD COLUMN origin_room_id TEXT;
