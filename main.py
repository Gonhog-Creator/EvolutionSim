import pygame
import random
import numpy as np

# Initialize Pygame
pygame.init()

# Screen dimensions
WIDTH, HEIGHT = 1000, 700  # Increased height to give more room
SIM_WIDTH = 600  # Simulation width
NEURAL_NET_WIDTH = WIDTH - SIM_WIDTH  # Neural network display width
screen = pygame.display.set_mode((WIDTH, HEIGHT))
pygame.display.set_caption("Natural Evolution Simulation")

# Colors
WHITE = (255, 255, 255)
BLACK = (0, 0, 0)
BLUE = (0, 0, 255)
RED = (255, 0, 0)
GREY = (200, 200, 200)

# Neural network parameters
num_input_neurons = 4  # Input neurons
num_output_neurons = 4  # up, down, left, right
num_hidden_neurons = 3  # Example hidden layer

# Parameters for subjects
num_subjects = 1000
mutation_rate = 0.05  # Chance of mutation affecting the subject
mutation_threshold = 500  # No mutation for the first 500 steps
total_steps = 0  # To track the total steps


# Subject class
class Subject:
    def __init__(self, x, y):
        self.x = x
        self.y = y
        self.neural_network = self.create_neural_network()
        self.alive = True

    def create_neural_network(self):
        # Random weights for a simple feed-forward neural network (input -> hidden -> output)
        input_to_hidden = np.random.randn(num_input_neurons, num_hidden_neurons)
        hidden_to_output = np.random.randn(num_hidden_neurons, num_output_neurons)
        return {'input_to_hidden': input_to_hidden, 'hidden_to_output': hidden_to_output}

    def mutate(self):
        # Randomly mutate the neural network (modify weights)
        if random.random() < mutation_rate:
            mutation = np.random.randn(*self.neural_network['input_to_hidden'].shape)
            self.neural_network['input_to_hidden'] += mutation
        if random.random() < mutation_rate:
            mutation = np.random.randn(*self.neural_network['hidden_to_output'].shape)
            self.neural_network['hidden_to_output'] += mutation

    def move(self):
        # Get input (X, Y position normalized)
        input_data = np.array([self.x / WIDTH, self.y / HEIGHT, random.random(), random.random()])

        # Forward pass through the neural network
        hidden_layer = np.dot(input_data, self.neural_network['input_to_hidden'])
        output = np.dot(hidden_layer, self.neural_network['hidden_to_output'])

        # Decision based on the output
        move_direction = np.argmax(output)
        if move_direction == 0:  # Move up
            self.y -= 5
        elif move_direction == 1:  # Move down
            self.y += 5
        elif move_direction == 2:  # Move left
            self.x -= 5
        elif move_direction == 3:  # Move right
            self.x += 5

        # Keep the subject inside the window
        self.x = max(0, min(SIM_WIDTH, self.x))
        self.y = max(0, min(HEIGHT - 100, self.y))  # Ensure the subject stays within the vertical bounds

    def reproduce(self, partner):
        # Create an offspring by averaging the weights of two parents (self and partner)
        offspring = Subject(random.randint(0, SIM_WIDTH), random.randint(0, HEIGHT - 100))
        offspring.neural_network['input_to_hidden'] = (self.neural_network['input_to_hidden'] + partner.neural_network[
            'input_to_hidden']) / 2
        offspring.neural_network['hidden_to_output'] = (self.neural_network['hidden_to_output'] +
                                                        partner.neural_network['hidden_to_output']) / 2
        return offspring

    def collide(self, other):
        # Check for collision with another subject
        if abs(self.x - other.x) < 10 and abs(self.y - other.y) < 10:
            # Move one of the subjects if there's a collision
            self.x += random.choice([-1, 1]) * 5
            self.y += random.choice([-1, 1]) * 5


# Create subjects
subjects = [Subject(random.randint(0, SIM_WIDTH), random.randint(0, HEIGHT - 100)) for _ in range(num_subjects)]

# Font for displaying the number of subjects and weights
font = pygame.font.SysFont(None, 24)

# Simulation iteration count and total steps
iterations = 0
current_simulation = 1

# Toggle neural network visibility
show_neural_network = False
show_graph = False  # Graph visibility toggle

# Data for tracking survivor statistics for graphing
survivor_data = []  # Track survivors for each generation

# Button for toggling neural network visibility
button_rect = pygame.Rect(SIM_WIDTH + 20, 170, 160, 30)  # Adjusted position of the button to bottom of the info panel
button_rect_graph = pygame.Rect(SIM_WIDTH + 20, 210, 160, 30)  # Button for showing graph


def draw_subjects():
    for subject in subjects:
        if subject.alive:
            pygame.draw.circle(screen, BLUE, (subject.x, subject.y), 5)


def draw_neural_network(subject):
    # Only draw the neural network if it's visible
    if not show_neural_network:
        return

    start_x = SIM_WIDTH + 20
    start_y = 250  # Start position below the info panel
    layer_spacing = 100
    neuron_radius = 20

    # Draw input layer (X, Y position)
    for i in range(num_input_neurons):
        pygame.draw.circle(screen, BLUE, (start_x, start_y + i * layer_spacing), neuron_radius)
        text = font.render(f'Input {i + 1}', True, BLACK)
        screen.blit(text, (start_x + 30, start_y + i * layer_spacing - 10))

    # Draw hidden layer
    for i in range(num_hidden_neurons):
        pygame.draw.circle(screen, BLUE, (start_x + 150, start_y + i * layer_spacing), neuron_radius)
        text = font.render(f'Hidden {i + 1}', True, BLACK)
        screen.blit(text, (start_x + 180, start_y + i * layer_spacing - 10))

    # Draw output layer
    for i in range(num_output_neurons):
        pygame.draw.circle(screen, BLUE, (start_x + 300, start_y + i * layer_spacing), neuron_radius)
        text = font.render(f'Output {i + 1}', True, BLACK)
        screen.blit(text, (start_x + 330, start_y + i * layer_spacing - 10))

    # Draw connections and weights between layers (only for the first subject)
    for i in range(num_input_neurons):
        for j in range(num_hidden_neurons):
            weight = subject.neural_network['input_to_hidden'][i][j]
            pygame.draw.line(screen, BLACK, (start_x + neuron_radius, start_y + i * layer_spacing),
                             (start_x + 150, start_y + j * layer_spacing), 2)
            weight_text = font.render(f'{weight:.2f}', True, BLACK)
            weight_x = start_x + 80
            weight_y = start_y + i * layer_spacing + j * 10 - 10
            screen.blit(weight_text, (weight_x, weight_y))

    for j in range(num_hidden_neurons):
        for k in range(num_output_neurons):
            weight = subject.neural_network['hidden_to_output'][j][k]
            pygame.draw.line(screen, BLACK, (start_x + 150, start_y + j * layer_spacing),
                             (start_x + 300, start_y + k * layer_spacing), 2)
            weight_text = font.render(f'{weight:.2f}', True, BLACK)
            weight_x = start_x + 230
            weight_y = start_y + j * layer_spacing + k * 10 - 10
            screen.blit(weight_text, (weight_x, weight_y))


def draw_info_panel():
    info_panel_rect = pygame.Rect(SIM_WIDTH, 0, NEURAL_NET_WIDTH, 250)  # Increased height of the info panel
    pygame.draw.rect(screen, GREY, info_panel_rect)  # Background of the panel

    # Display the information in a structured list format
    info_text = [
        f"Subjects: {num_subjects}",
        f"Input Neurons: {num_input_neurons}",
        f"Hidden Neurons: {num_hidden_neurons}",
        f"Output Neurons: {num_output_neurons}",
        f"Iterations: {iterations}",
        f"Total Steps: {total_steps}",
        f"Simulation: {current_simulation}",
    ]
    y_offset = 10
    for line in info_text:
        rendered_text = font.render(line, True, BLACK)
        screen.blit(rendered_text, (SIM_WIDTH + 20, y_offset))
        y_offset += 25

    # Buttons layout at the bottom of the info panel
    pygame.draw.rect(screen, BLUE, button_rect)
    button_text = font.render("Toggle Network", True, WHITE)
    screen.blit(button_text, (button_rect.x + 20, button_rect.y + 5))

    pygame.draw.rect(screen, BLUE, button_rect_graph)
    button_text_graph = font.render("Show Survivors Graph", True, WHITE)
    screen.blit(button_text_graph, (button_rect_graph.x + 10, button_rect_graph.y + 5))


# visualization.py (modifications)
def draw_survivors_graph():
    if not show_graph:
        return

    # Adjust graph position to the middle-right
    graph_start_x = SIM_WIDTH + 20
    graph_start_y = 280  # Start position below the info panel
    graph_width = 300  # Set a width for the graph
    graph_height = 100  # Set a height for the graph
    max_y = 100  # Max Y-value for survival percentage (0-100%)

    # Draw graph background (white rectangle for visibility)
    pygame.draw.rect(screen, WHITE, (graph_start_x, graph_start_y, graph_width, graph_height))
    pygame.draw.rect(screen, GREY, (graph_start_x, graph_start_y, graph_width, graph_height), 2)  # Border for graph

    # Drawing X and Y axes with labels
    pygame.draw.line(screen, BLACK, (graph_start_x, graph_start_y + graph_height),
                     (graph_start_x + graph_width, graph_start_y + graph_height))  # X-axis
    pygame.draw.line(screen, BLACK, (graph_start_x, graph_start_y),
                     (graph_start_x, graph_start_y + graph_height))  # Y-axis

    # Plotting the survivor data (line graph)
    step_x = graph_width // (len(survivor_data) - 1) if len(survivor_data) > 1 else 1
    for i in range(1, len(survivor_data)):
        pygame.draw.line(screen, BLUE,
                         (graph_start_x + (i-1) * step_x, graph_start_y + graph_height - int(survivor_data[i-1])),
                         (graph_start_x + i * step_x, graph_start_y + graph_height - int(survivor_data[i])), 2)

    # Add text for Y and X labels
    # Vertical Y-axis label ("Survivors (%)")
    y_label = font.render('Survivors (%)', True, BLACK)
    rotated_label = pygame.transform.rotate(y_label, 90)
    screen.blit(rotated_label, (graph_start_x - 80, graph_start_y + graph_height // 2 - 20))  # Adjusted position

    # X-axis label
    x_label = font.render('Iterations', True, BLACK)
    screen.blit(x_label, (graph_start_x + graph_width // 2 - 40, graph_start_y + graph_height + 15))

    # Optional: Add some tick marks and text for X and Y axes (e.g., 0, 20, 40... for Y-axis)
    for i in range(0, 101, 20):
        pygame.draw.line(screen, BLACK,
                         (graph_start_x - 5, graph_start_y + graph_height - (i * graph_height // 100)),
                         (graph_start_x + 5, graph_start_y + graph_height - (i * graph_height // 100)))
        label = font.render(f'{i}', True, BLACK)
        screen.blit(label, (graph_start_x - 30, graph_start_y + graph_height - (i * graph_height // 100) - 10))

    # X-axis tick marks and labels
    for i in range(0, len(survivor_data), len(survivor_data) // 10 if len(survivor_data) > 10 else 1):
        pygame.draw.line(screen, BLACK,
                         (graph_start_x + (i * step_x), graph_start_y + graph_height),
                         (graph_start_x + (i * step_x), graph_start_y + graph_height + 5))
        label = font.render(f'{i}', True, BLACK)
        screen.blit(label, (graph_start_x + (i * step_x) - 10, graph_start_y + graph_height + 5))

# Update survivor percentage calculation
def update_survivor_data(total_subjects, surviving_subjects):
    # Calculate the percentage of survivors out of the total population
    if total_subjects > 0:
        survivor_percentage = (len(surviving_subjects) / total_subjects) * 100
        survivor_data.append(survivor_percentage)  # Add the new data to the graph

# Define run_generation to calculate survivors and handle reproduction
def run_generation(subjects, num_subjects, survivor_data):
    # Select surviving subjects based on the criteria (e.g., right half of the screen)
    surviving_subjects = [subject for subject in subjects if subject.x > SIM_WIDTH / 2]  # Right half of the screen

    # Calculate the survivor percentage
    survivor_percentage = (len(surviving_subjects) / num_subjects) * 100
    survivor_data.append(survivor_percentage)  # Track the percentage for the graph

    # Reproduce new generation
    new_generation = []
    while len(new_generation) < num_subjects:
        parent1 = random.choice(surviving_subjects)
        parent2 = random.choice(surviving_subjects)
        offspring = parent1.reproduce(parent2)
        new_generation.append(offspring)

    # Update the subjects with the new generation
    print(f"Surviving subjects: {len(surviving_subjects)} / {num_subjects}")
    return new_generation


# Main simulation loop
def main():
    global total_steps, iterations, current_simulation, subjects, show_neural_network, show_graph, survivor_data

    running = True
    while running:
        screen.fill(WHITE)
        draw_info_panel()
        draw_subjects()

        for event in pygame.event.get():
            if event.type == pygame.QUIT:
                running = False
            if event.type == pygame.MOUSEBUTTONDOWN:
                if button_rect.collidepoint(event.pos):
                    show_neural_network = not show_neural_network
                if button_rect_graph.collidepoint(event.pos):
                    show_graph = not show_graph

        if total_steps < mutation_threshold:
            # Run the simulation without mutations
            for subject in subjects:
                subject.move()
        else:
            # Call run_generation() when mutations occur
            subjects = run_generation(subjects, num_subjects, survivor_data)
            total_steps = 0  # Reset the total steps for the next cycle
            current_simulation += 1  # Move to the next simulation round

        iterations += 1
        total_steps += 1

        # Display the graph when the button is clicked
        draw_survivors_graph()

        draw_neural_network(subjects[0])  # Show the neural network of the first subject by default

        pygame.display.flip()
        pygame.time.Clock().tick(600)

    pygame.quit()



if __name__ == "__main__":
    main()