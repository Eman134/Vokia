-- Worktree escolhido no composer: o pedido enfileirado sai na mesma pasta.
ALTER TABLE queued_requests ADD COLUMN worktree_path TEXT;
