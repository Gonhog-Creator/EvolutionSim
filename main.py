import pygame
import random
from concurrent.futures import ThreadPoolExecutor
from parameters import SIM_WIDTH, SIM_HEIGHT, num_subjects, iterations, max_steps, subject_size
from subject import Subject  # Import constants and class
import visuals
import worldGrid

# Initialize Pygame and global parameters
pygame.init()
screen = pygame.display.set_mode((1000, 1000), pygame.RESIZABLE)
world_grid = worldGrid.WorldGrid(SIM_WIDTH, SIM_HEIGHT, 20)
pygame.display.set_caption("Natural Evolution Simulation")
sim_rect = pygame.Rect(0, 0, SIM_WIDTH, SIM_HEIGHT)
sim_rect.centerx = screen.get_width() / 4
sim_rect.centery = screen.get_height() / 2
total_steps = 0
current_simulation = 1
# Define the information panel rectangle
info_panel_rect = pygame.Rect(0, 0, 200, 200)
info_panel_rect.centerx = screen.get_width() * 3 / 4
info_panel_rect.top = 50  # Move the info panel up

# Define the chart rectangle
chart_rect = pygame.Rect(0, 0, 200, 200)
chart_rect.centerx = screen.get_width() * 3 / 4
chart_rect.top = info_panel_rect.bottom + 20

# Define the neural network rectangle
nn_rect = pygame.Rect(0, 0, 200, 200)
nn_rect.centerx = screen.get_width() * 3 / 4
nn_rect.top = chart_rect.bottom + 20

# Initialize font
font = pygame.font.SysFont(None, 24)
visuals.font = font  # Pass the font object to the visuals module

# Create initial subjects
subjects = [Subject(random.randint(0, SIM_WIDTH - num_subjects),
                    random.randint(0, SIM_HEIGHT - 100 - num_subjects), world_grid)
            for _ in range(num_subjects)]

# Survivor data: list of dicts with 'generation' and 'survival_rate'
survivor_data = []

# Toggle flags
show_neural_network = False
show_graph = False


def cullSubjectsAndReproduce():
    global subjects, survival_rate, survivor_data, current_simulation
    survivors = [s for s in subjects if s.x >= SIM_WIDTH / 2]
    if len(survivors) == 0:
        survivors = subjects
    survival_rate = (len(survivors) / num_subjects) * 100
    print(survival_rate)
    survivor_data.append({'generation': current_simulation, 'survival_rate': survival_rate})
    new_subjects = []
    for _ in range(num_subjects):
        parent1 = random.choice(survivors)
        parent2 = random.choice(survivors)
        child = parent1.reproduce(parent2)
        child.mutate()  # Apply mutation to the child
        new_subjects.append(child)
    subjects = new_subjects


# Main loop
running = True
clock = pygame.time.Clock()
last_info_panel_update = 0
button_nn, button_graph = visuals.draw_info_panel(screen, iterations, total_steps, current_simulation, num_subjects, sum(1 for s in subjects if s.alive), info_panel_rect)
# For thread-safe simulation updates, we use a ThreadPoolExecutor
executor = ThreadPoolExecutor(max_workers=8)
while running:
    for event in pygame.event.get():
        if event.type == pygame.QUIT:
            running = False
        elif event.type == pygame.VIDEORESIZE:
            screen = pygame.display.set_mode((event.w, event.h), pygame.RESIZABLE)
            sim_rect.centerx = screen.get_width() / 4
            sim_rect.centery = screen.get_height() / 2
            info_panel_rect.centerx = screen.get_width() * 3 / 4
            info_panel_rect.centery = screen.get_height() / 2
            nn_rect.centerx = screen.get_width() * 3 / 4
            nn_rect.top = chart_rect.bottom + 20
            chart_rect.centerx = screen.get_width() * 3 / 4
            chart_rect.top = info_panel_rect.bottom + 20
            last_info_panel_update = 0
        elif event.type == pygame.MOUSEBUTTONDOWN:
            if button_nn.collidepoint(event.pos):
                show_neural_network = not show_neural_network
            if button_graph.collidepoint(event.pos):
                show_graph = not show_graph

    # Draw everything
    screen.fill((255, 255, 255))  # White background
    pygame.draw.rect(screen, (0, 0, 0), sim_rect, 1)  # Black border

    # Update the information panel
    if last_info_panel_update != iterations:
        visuals.draw_info_panel(screen, iterations, total_steps, current_simulation, num_subjects,
                                sum(1 for s in subjects if s.alive), info_panel_rect)
        last_info_panel_update = iterations

    # Handle events
    for event in pygame.event.get():
        if event.type == pygame.QUIT:
            running = False
        elif event.type == pygame.MOUSEBUTTONDOWN:
            if button_nn.collidepoint(event.pos):
                show_neural_network = not show_neural_network
            if button_graph.collidepoint(event.pos):
                show_graph = not show_graph

    # Update subjects in parallel (movement, mutation, age increment)
    futures = []
    for subject in subjects:
        if subject.alive:
            pygame.draw.circle(screen, (0, 0, 255),
         (subject.x + sim_rect.left, subject.y + sim_rect.top), subject_size // 2)
            futures.append(executor.submit(subject.move, sim_rect.width, sim_rect.height, subjects))
            futures.append(executor.submit(subject.increment_age, max_steps))
    # Wait for threads to complete (simple synchronization)
    for future in futures:
        future.result()

    total_steps += 1
    iterations += 1

    # End of simulation cycle: kill subjects on left and reproduce new ones from survivors on right
    if total_steps >= max_steps:
        cullSubjectsAndReproduce()
        total_steps = 0
        current_simulation += 1

    # Draw neural network (of first subject), and survivors graph
    if show_neural_network:
        visuals.draw_neural_network(screen, subjects[0] if subjects else None)
    if show_graph:
        visuals.draw_survivors_graph(screen, survivor_data)
    visuals.visualize_world_grid(world_grid, SIM_WIDTH, SIM_HEIGHT)
    pygame.display.flip()
    clock.tick(60)

executor.shutdown()
pygame.quit()
