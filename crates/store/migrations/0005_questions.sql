-- A question is a post like any other. Nothing reads or writes `asks` and `answered_by` of a post any more.
UPDATE deliveries SET news = 'message' WHERE news = 'question';
DROP INDEX answers;
DROP INDEX open_asks;
