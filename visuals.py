import numpy as np
import pygame
from parameters import num_input_neurons, num_hidden_neurons, num_output_neurons, num_subjects
import matplotlib.pyplot as plt

# Constants for visuals
SIM_WIDTH = 600
NEURAL_NET_WIDTH = 400  # Right panel width
BLUE = (0, 0, 255)
BLACK = (0, 0, 0)

def draw_subjects(screen, subjects):
    for subject in subjects:
        if subject.alive:
            # Draw subjects as squares
            pygame.draw.rect(screen, (0, 0, 255), subject.get_rect())

def draw_info_panel(screen, iterations, total_steps, current_simulation, total_subjects, alive_count, rect):
    # Draw the info panel at the specified rect position
    pygame.draw.rect(screen, (200, 200, 200), rect)
    lines = [
        f"Iteration: {iterations}",
        f"Total Steps: {total_steps}",
        f"Simulation: {current_simulation}",
        f"Subjects: {total_subjects}",
        f"Alive: {alive_count}",
    ]
    y = 10
    for line in lines:
        text = font.render(line, True, (0, 0, 0))
        screen.blit(text, (rect.x + 20, rect.y + y))
        y += 30

    # Draw buttons in info panel:
    button_nn = pygame.Rect(rect.x + 20, rect.y + 220, 160, 30)
    button_graph = pygame.Rect(rect.x + 200, rect.y + 220, 160, 30)
    pygame.draw.rect(screen, (0, 0, 255), button_nn)
    pygame.draw.rect(screen, (0, 0, 255), button_graph)
    text_nn = font.render("Toggle NN", True, (255, 255, 255))
    text_graph = font.render("Toggle Graph", True, (255, 255, 255))
    screen.blit(text_nn, (button_nn.x + 20, button_nn.y + 5))
    screen.blit(text_graph, (button_graph.x + 10, button_graph.y + 5))
    return button_nn, button_graph

def draw_neural_network(screen, subject):
    # Only draw the neural network if it's visible
    if subject is None:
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

def draw_survivors_graph(screen, survivor_data):
    if len(survivor_data) < 2:
        return
    # Define graph area (centered in right panel at bottom)
    graph_rect = pygame.Rect(SIM_WIDTH + 20, 450, 500, 150)
    pygame.draw.rect(screen, (255, 255, 255), graph_rect)
    pygame.draw.rect(screen, (0, 0, 0), graph_rect, 2)
    # Draw axes
    pygame.draw.line(screen, (0, 0, 0), (graph_rect.x, graph_rect.y + graph_rect.height),
                     (graph_rect.x + graph_rect.width, graph_rect.y + graph_rect.height), 2)
    pygame.draw.line(screen, (0, 0, 0), (graph_rect.x, graph_rect.y),
                     (graph_rect.x, graph_rect.y + graph_rect.height), 2)
    n = len(survivor_data)
    step_x = graph_rect.width / (n - 1) if n > 1 else graph_rect.width
    points = []
    for i, data in enumerate(survivor_data):
        rate = data['survival_rate']  # Already a percentage 0-100
        x = graph_rect.x + i * step_x
        y = graph_rect.y + graph_rect.height - (rate / 100 * graph_rect.height)
        points.append((x, y))
    for i in range(1, len(points)):
        pygame.draw.line(screen, (0, 0, 255), points[i-1], points[i], 2)
    # Y-axis ticks
    for r in range(0, 101, 20):
        y = graph_rect.y + graph_rect.height - (r / 100 * graph_rect.height)
        pygame.draw.line(screen, (0, 0, 0), (graph_rect.x - 5, y), (graph_rect.x + 5, y), 2)
        tick_label = font.render(f"{r}%", True, (0, 0, 0))
        screen.blit(tick_label, (graph_rect.x - 40, y - 10))
    # X-axis: show only start and end
    start_label = font.render("0", True, (0, 0, 0))
    end_label = font.render(f"{n-1}", True, (0, 0, 0))
    screen.blit(start_label, (graph_rect.x, graph_rect.y + graph_rect.height + 5))
    screen.blit(end_label, (graph_rect.x + graph_rect.width - 20, graph_rect.y + graph_rect.height + 5))
    # Axis labels
    x_axis_label = font.render("Generation", True, (0, 0, 0))
    screen.blit(x_axis_label, (graph_rect.x + graph_rect.width / 2 - 40, graph_rect.y + graph_rect.height + 25))
    y_axis_label = font.render("Survival (%)", True, (0, 0, 0))
    rotated = pygame.transform.rotate(y_axis_label, 90)
    screen.blit(rotated, (graph_rect.x - 70, graph_rect.y + graph_rect.height / 2 - 20))

def visualize_world_grid(world_grid, sim_width, sim_height):
    grid = np.zeros((sim_height, sim_width))
    for x in range(sim_width):
        for y in range(sim_height):
            if world_grid.get_occupied(x, y):
                grid[y, x] = 1

    plt.imshow(grid, cmap='binary')
    plt.draw()
    plt.pause(0.01)
    plt.clf()
