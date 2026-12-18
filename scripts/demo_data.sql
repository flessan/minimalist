-- Run ONLY against an isolated database initialized by minimalist --debug.
-- See docs/DEVELOPMENT.md. Never clear a user's existing tasks.
PRAGMA foreign_keys = ON;
BEGIN;
INSERT INTO backends (uuid,backend_type,name,credentials) VALUES (zeroblob(16),'demo','Demo','{}');
INSERT INTO projects (uuid, backend_uuid, remote_id, name, color, is_favorite, is_inbox_project, order_index, parent_uuid) VALUES
 (randomblob(16),zeroblob(16),'inbox','Inbox','grey',0,1,0,NULL),
 (randomblob(16),zeroblob(16),'work','Work','blue',1,0,1,NULL),
 (randomblob(16),zeroblob(16),'personal','Personal','green',0,0,2,NULL);
INSERT INTO projects (uuid,backend_uuid,remote_id,name,color,is_favorite,is_inbox_project,order_index,parent_uuid)
 SELECT randomblob(16),backend_uuid,'app','Mobile App','teal',0,0,3,uuid FROM projects WHERE remote_id='work' AND backend_uuid=zeroblob(16);
INSERT INTO labels (uuid,backend_uuid,remote_id,name,order_index,is_favorite) VALUES (randomblob(16),zeroblob(16),'urgent','urgent',1,0);
INSERT INTO tasks (uuid,backend_uuid,remote_id,content,project_uuid,priority,order_index,due_date,is_recurring,is_completed,is_deleted)
 SELECT randomblob(16),backend_uuid,'release','Prepare release',uuid,3,1,date('now','localtime','+1 day'),0,0,0 FROM projects WHERE backend_uuid=zeroblob(16) AND remote_id='app';
INSERT INTO tasks (uuid,backend_uuid,remote_id,content,project_uuid,parent_uuid,priority,order_index,due_date,is_recurring,is_completed,is_deleted)
 SELECT randomblob(16),backend_uuid,'review','Review changes',project_uuid,uuid,4,1,date('now','localtime'),0,0,0 FROM tasks WHERE remote_id='release' AND backend_uuid=zeroblob(16);
INSERT INTO task_labels (task_uuid,label_uuid) SELECT tasks.uuid,labels.uuid FROM tasks JOIN labels USING (backend_uuid) WHERE tasks.backend_uuid=zeroblob(16) AND tasks.remote_id='review' AND labels.remote_id='urgent';
COMMIT;
