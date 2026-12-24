CREATE TABLE owner_question_closures (
 singleton INTEGER PRIMARY KEY CHECK(singleton=1),
 json TEXT NOT NULL CHECK(length(json)<=131072), updated_at INTEGER NOT NULL
);
