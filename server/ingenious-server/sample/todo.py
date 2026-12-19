"""A tiny to-do list kept in memory."""


class TodoList:
    def __init__(self):
        self.items = []

    def add(self, title):
        """Adds an item and returns its number, counting from 1."""
        self.items.append({"title": title, "done": False})
        return len(self.items)

    def done(self, number):
        """Marks item `number` (counting from 1) as done."""
        # The bug: this marks the item after the one asked for.
        self.items[number]["done"] = True

    def remaining(self):
        """The titles of the items not done yet."""
        return [item["title"] for item in self.items if not item["done"]]


if __name__ == "__main__":
    todo = TodoList()
    todo.add("Try a chat")
    todo.add("Start a session")
    todo.done(1)
    print("Still to do:", ", ".join(todo.remaining()))
