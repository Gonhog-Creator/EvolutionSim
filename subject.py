import random
import numpy as np
import pygame
from parameters import SIM_WIDTH, SIM_HEIGHT, num_input_neurons, num_hidden_neurons, num_output_neurons, mutation_rate, subject_size
import worldGrid

class Subject:
    def __init__(self, x, y, world_grid):
        self.x = x
        self.y = y
        self.neural_network = self.create_neural_network()
        self.alive = True
        self.age = 0  # in simulation steps
        self.world_grid = world_grid
        self.subject_size = subject_size

    def create_neural_network(self):
        # Create a simple feed-forward network with random weights
        input_to_hidden = np.random.randn(num_input_neurons, num_hidden_neurons)
        hidden_to_output = np.random.randn(num_hidden_neurons, num_output_neurons)
        return {'input_to_hidden': input_to_hidden, 'hidden_to_output': hidden_to_output}

    def mutate(self):
        if random.random() < mutation_rate:
            mutation = np.random.randn(*self.neural_network['input_to_hidden'].shape)
            self.neural_network['input_to_hidden'] += mutation
        if random.random() < mutation_rate:
            mutation = np.random.randn(*self.neural_network['hidden_to_output'].shape)
            self.neural_network['hidden_to_output'] += mutation

    def move(self, sim_width, sim_height, subjects):
        # Normalize position inputs
        input_data = np.array([self.x / sim_width, self.y / sim_height, random.random(), random.random()])
        hidden_layer = np.dot(input_data, self.neural_network['input_to_hidden'])
        output = np.dot(hidden_layer, self.neural_network['hidden_to_output'])

        # Define the possible directions
        directions = [
            (-1, -1),  # top-left
            (0, -1),  # top
            (1, -1),  # top-right
            (-1, 0),  # left
            (0, 0),  # stay in place
            (1, 0),  # right
            (-1, 1),  # bottom-left
            (0, 1),  # bottom
            (1, 1)  # bottom-right
        ]

        # Choose a direction based on the output
        move_direction = np.argmax(output)
        if move_direction >= len(directions):
            move_direction = len(directions) - 1
        dx, dy = directions[move_direction]

        # Calculate the new position
        new_x = self.x + dx * self.subject_size
        new_y = self.y + dy * self.subject_size

        # Check if the new location is occupied
        if self.world_grid.get_occupied(new_x, new_y):
            # If the location is occupied, don't move
            return

        # Update the occupied status of the current location
        self.world_grid.set_occupied(self.x, self.y, False)

        # Update the position of the subject
        self.x = new_x
        self.y = new_y

        # Update the occupied status of the new location
        self.world_grid.set_occupied(self.x, self.y, True)

        # Keep within bounds
        self.x = max(0, min(sim_width - self.subject_size, self.x))
        self.y = max(0, min(sim_height - self.subject_size, self.y))

    def reproduce(self, other):
        child = Subject(random.randint(0, SIM_WIDTH), random.randint(0, SIM_HEIGHT), self.world_grid)
        child.neural_network = {key: (self.neural_network.get(key, 0) + other.neural_network.get(key, 0)) / 2 for key in
                                self.neural_network}
        return child

    def get_rect(self):
        return pygame.Rect(self.x, self.y, subject_size, subject_size)

    def collide(self, other):
        # Simple bounding-box collision: if rectangles overlap, nudge this subject
        if self.get_rect().colliderect(other.get_rect()):
            # Nudge this subject away slightly
            self.x += random.choice([-1, 1]) * 5
            self.y += random.choice([-1, 1]) * 5
            # Keep in bounds
            self.x = max(0, self.x)
            self.y = max(0, self.y)

    def increment_age(self, max_age):
        self.age += 1
        if self.age >= max_age:
            self.alive = False

    def draw(self, screen):
        pygame.draw.circle(screen, (255, 0, 0), (self.x, self.y), self.subject_size // 2)
