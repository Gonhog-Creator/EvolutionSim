# visualization.py
import pygame
from simulation import Subject, simulate_step, get_survival_percentage, reproduce_population

# Pygame setup
pygame.init()
WIDTH, HEIGHT = 1000, 700
SIM_WIDTH = 600
screen = pygame.display.set_mode((WIDTH, HEIGHT))
pygame.display.set_caption("Natural Evolution Simulation")

WHITE = (255, 255, 255)
BLUE = (0, 0, 255)
GREY = (200, 200, 200)
BLACK = (0, 0, 0)

font = pygame.font.SysFont(None, 24)

# Create subjects
subjects = [Subject(random.randint(0, SIM_WIDTH), random.randint(0, HEIGHT - 100)) for _ in range(10)]

# Info panel layout
button_rect = pygame.Rect(SIM_WIDTH + 20, 170, 160, 30)
button_rect_graph = pygame.Rect(SIM_WIDTH + 20, 210, 160, 30)

show_neural_network = False
show_graph = False
survivor_data = []

def draw_subjects():
    for subject in subjects:
        if subject.alive:
            pygame.draw.circle(screen, BLUE, (subject.x, subject.y), 5)

def draw_info_panel():
    info_panel_rect = pygame.Rect(SIM_WIDTH, 0, 400, 250)
    pygame.draw.rect(screen, GREY, info_panel_rect)

    info_text = [
        f"Subjects: {len(subjects)}",
        f"Iterations: {iterations}",
        f"Simulation: {current_simulation}",
    ]
    y_offset = 10
    for line in info_text:
        rendered_text = font.render(line, True, BLACK)
        screen.blit(rendered_text, (SIM_WIDTH + 20, y_offset))
        y_offset += 25

    pygame.draw.rect(screen, BLUE, button_rect)
    button_text = font.render("Toggle Network", True, WHITE)
    screen.blit(button_text, (button_rect.x + 20, button_rect.y + 5))

    pygame.draw.rect(screen, BLUE, button_rect_graph)
    button_text_graph = font.render("Show Survivors Graph", True, WHITE)
    screen.blit(button_text_graph, (button_rect_graph.x + 10, button_rect_graph.y + 5))

def draw_survivors_graph():
    if not show_graph:
        return

    graph_start_x = SIM_WIDTH + 20
    graph_start_y = 280  # Below the info panel
    max_y = 100
    step_x = 5
    for i in range(1, len(survivor_data)):
        pygame.draw.line(screen, BLUE,
                         (graph_start_x + (i-1) * step_x, graph_start_y + (100 - survivor_data[i-1])),
                         (graph_start_x + i * step_x, graph_start_y + (100 - survivor_data[i])), 2)

def draw_neural_network(subject):
    if not show_neural_network:
        return
    start_x = SIM_WIDTH + 20
    start_y = 250
    layer_spacing = 100
    neuron_radius = 20

    for i in range(4):
        pygame.draw.circle(screen, BLUE, (start_x, start_y + i * layer_spacing), neuron_radius)
        text = font.render(f'Input {i+1}', True, BLACK)
        screen.blit(text, (start_x + 30, start_y + i * layer_spacing - 10))

    for i in range(3):
        pygame.draw.circle(screen, BLUE, (start_x + 150, start_y + i * layer_spacing), neuron_radius)
        text = font.render(f'Hidden {i+1}', True, BLACK)
        screen.blit(text, (start_x + 180, start_y + i * layer_spacing - 10))

    for i in range(4):
        pygame.draw.circle(screen, BLUE, (start_x + 300, start_y + i * layer_spacing), neuron_radius)
        text = font.render(f'Output {i+1}', True, BLACK)
        screen.blit(text, (start_x + 330, start_y + i * layer_spacing - 10))

def main():
    global subjects, survivor_data, total_steps, iterations, current_simulation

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

        simulate_step(subjects)
        if total_steps >= mutation_threshold:
            survivor_percentage = get_survival_percentage(subjects)
            survivor_data.append(survivor_percentage)
            subjects = reproduce_population(subjects)
            total_steps = 0
            current_simulation += 1

        draw_survivors_graph()
        draw_neural_network(subjects[0])
        pygame.display.flip()
        pygame.time.Clock().tick(60)

if __name__ == "__main__":
    main()
