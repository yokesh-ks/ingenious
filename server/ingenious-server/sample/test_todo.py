import unittest

from todo import TodoList


class TodoListTest(unittest.TestCase):
    def test_new_items_are_remaining(self):
        todo = TodoList()
        todo.add("one")
        todo.add("two")
        self.assertEqual(todo.remaining(), ["one", "two"])

    def test_done_marks_the_item_asked_for(self):
        todo = TodoList()
        todo.add("one")
        todo.add("two")
        todo.done(1)
        self.assertEqual(todo.remaining(), ["two"])


if __name__ == "__main__":
    unittest.main()
