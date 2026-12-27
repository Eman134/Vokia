-- Falha do último turno da thread, mostrada até ser dispensada.
ALTER TABLE ephemeral_rooms ADD COLUMN last_error TEXT;
