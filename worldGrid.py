


class WorldGrid:
    def __init__(self, width, height, subject_size):
        self.width = width
        self.height = height
        self.subject_size = subject_size
        self.grid = [[False for _ in range(height // subject_size)] for _ in range(width // subject_size)]

    def get_occupied(self, x, y):
        grid_x = x // self.subject_size
        grid_y = y // self.subject_size
        if grid_x < 0 or grid_x >= len(self.grid) or grid_y < 0 or grid_y >= len(self.grid[0]):
            return False
        return self.grid[grid_x][grid_y]

    def set_occupied(self, x, y, occupied):
        grid_x = x // self.subject_size
        grid_y = y // self.subject_size
        if grid_x < 0 or grid_x >= len(self.grid) or grid_y < 0 or grid_y >= len(self.grid[0]):
            return
        self.grid[grid_x][grid_y] = occupied