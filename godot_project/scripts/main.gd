extends Node2D

@onready var simulation = $EvolutionSim
@onready var ui = $UI
@onready var camera = $Camera2D

var is_paused = false
var simulation_speed = 1.0

func _ready():
    # Connect UI signals
    ui.connect("start_simulation", Callable(self, "_on_start_simulation"))
    ui.connect("stop_simulation", Callable(self, "_on_stop_simulation"))
    ui.connect("set_speed", Callable(self, "_on_set_speed"))
    
    # Start with a small simulation
    start_simulation(100, 100, 16.0)

func _process(delta):
    if !is_paused and simulation.is_running():
        # Update camera to follow simulation
        update_camera()
        
        # Update UI
        ui.update_stats({
            "population": simulation.get_population(),
            "time": simulation.get_simulation_time(),
            "speed": simulation_speed
        })

func start_simulation(width: int, height: int, tile_size: float):
    simulation.start_simulation(width, height, tile_size)
    ui.set_simulation_running(true)
    is_paused = false
    
    # Center camera on simulation
    var sim_size = Vector2(width * tile_size, height * tile_size)
    camera.position = sim_size / 2.0
    camera.zoom = Vector2.ONE * max(
        sim_size.x / get_viewport_rect().size.x,
        sim_size.y / get_viewport_rect().size.y
    ) * 1.1

func update_camera():
    # Simple camera follow logic - could be enhanced to follow organisms
    pass

# UI Signal Handlers
func _on_start_simulation():
    if !simulation.is_running():
        start_simulation(100, 100, 16.0)
    is_paused = false
    simulation.set_time_scale(simulation_speed)

func _on_stop_simulation():
    is_paused = true
    simulation.set_time_scale(0.0)

func _on_set_speed(speed: float):
    simulation_speed = speed
    if !is_paused:
        simulation.set_time_scale(simulation_speed)

# Input handling
func _unhandled_input(event):
    # Camera controls
    if event is InputEventMouseButton:
        if event.pressed:
            if event.button_index == MOUSE_BUTTON_WHEEL_UP:
                camera.zoom *= 0.9
            elif event.button_index == MOUSE_BUTTON_WHEEL_DOWN:
                camera.zoom *= 1.1
    
    # Pan camera with middle mouse
    if event is InputEventMouseMotion and event.button_mask & MOUSE_BUTTON_MASK_MIDDLE:
        camera.position -= event.relative / camera.zoom
    
    # Pause/Resume with space
    if event.is_action_pressed("ui_cancel"):
        if is_paused:
            _on_start_simulation()
        else:
            _on_stop_simulation()
