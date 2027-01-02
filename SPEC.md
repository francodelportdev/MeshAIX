# MeshAIX: especificación v0.1

Mesh (malla 3D) + AI (inteligencia artificial) + X (xtreme). App para crear modelos 3D con agentes.

- Nombre visible: `MeshAIX`.
- Repositorio, paquetes y servidor MCP: `meshaix`, en minúsculas.
- Archivo de proyecto: `.meshaix`.
- MeshAIX tiene motor de geometría propio. No usa el binario ni el código de Sculta, que solo sirvió de inspiración.

## 1. Objetivo

App de escritorio de código abierto para que alguien que no sabe modelar cree modelos 3D para videojuegos hablando con un agente. Cada usuario conecta el modelo de IA que quiera. Ve el resultado en tiempo real, importa texturas, las nombra en el chat y exporta.

**Prueba de éxito:** el usuario importa `madera.png`, escribe "haceme un barco con esa madera en el casco y una campana dorada", lo ve aparecer, toca la campana, pide "más grande" y exporta un `.glb` que abre con su textura en Godot.

## 2. Alcance

| Entra en v0.1 | Queda para después |
|---|---|
| Chat con cualquier modelo: API compatible con OpenAI, API de Anthropic, modelos locales o Claude Code | Varios agentes trabajando a la vez |
| Visor 3D con sombras y reflejos, y selección de piezas | Escultura manual con pincel |
| Inspector de piezas, materiales y texturas, con una docena de texturas incluidas | Pintar texturas, editor de UV |
| Importar PNG, JPG, WebP, GLB, OBJ, STL | Importar FBX y .blend |
| Exportar GLB, OBJ, STL | FBX, USDZ, STEP |
| Deshacer y rehacer | Personajes, esqueleto y animación |
| Linux (plataforma principal), Windows y macOS | Conexión con Blender y otros programas |
| | Editor de recetas (sección 12) |
| | Parámetros del modelo, en la v0.2 (sección 12) |

## 3. Tecnología

- Escritorio: Tauri 2 (Rust).
- Interfaz: React, TypeScript, Tailwind.
- Visor: Three.js con React Three Fiber.
- Motor de geometría: propio, en Rust, dentro de la app (sección 6). Para unir y cortar sólidos usa `manifold-rust`, una versión de Manifold en Rust puro (Apache-2.0). Ver `docs/decisions/0002-manifold-rust.md`.
- Agente: capa de proveedores intercambiables (sección 7). Ningún modelo es obligatorio.
- Licencia: GPL-3.0-or-later por defecto. Sin Sculta ya no es obligatoria; el dueño la confirma antes de publicar. Incluir los avisos de las librerías usadas en `THIRD_PARTY_NOTICES.md`.

## 4. Arquitectura

```
Usuario -> Chat -> Proveedor (API, local o Claude Code)
                        |
                        v
              Herramientas de la app -> Motor propio (Rust)
                        |                          |
               Estado del proyecto        Geometría binaria
                        |                          |
                        +------------+-------------+
                                     v
                            Visor 3D + Inspector
```

**Regla central:** la app es dueña del estado. El agente nunca edita archivos del proyecto; solo llama a las herramientas de la app. Los cambios manuales del inspector y los del agente pasan por los mismos comandos, y por eso comparten el historial de deshacer.

La geometría y las texturas van separadas:

- El motor genera la forma de cada pieza a partir de su receta (sección 6).
- La app aplica las texturas encima y arma el archivo final.

Así se puede cambiar una textura sin regenerar el modelo, y regenerar el modelo sin perder las texturas.

## 5. IDs únicos

Cada textura, malla importada y pieza tiene:

- `id`: interno y permanente, por ejemplo `tex_01JG7K3M`. No cambia nunca.
- `alias`: legible y único, por ejemplo `@madera-vieja`. En texturas y mallas sale del nombre del archivo y se puede editar. En piezas se genera a partir del nombre (sección 6).
- Una textura agrupa sus mapas (color, relieve, rugosidad y metal) bajo un solo `id` y alias.
- `tags`: palabras para encontrarlo, por ejemplo `madera, tabla, marrón`.

El usuario ve y escribe el alias. El proyecto y el agente guardan el `id`. Renombrar un alias no rompe nada.

### Detección mientras se escribe

1. **Con `@`:** abre una lista con miniaturas. Al elegir, inserta una referencia exacta.
2. **Sin `@`:** la app compara el texto con alias y tags (sin distinguir mayúsculas ni tildes, tolerando errores leves). Si coincide, muestra una sugerencia con miniatura.
3. **"Esta pieza" o "esto":** se refiere a la pieza seleccionada en el visor.

Reglas:

- La detección corre localmente, sin llamar al agente. Esperar 150 ms después de la última tecla.
- Una sugerencia no se aplica sola: el usuario la acepta con Tab o un toque.
- Si hay dos candidatos parecidos, mostrar los dos. No adivinar.
- Si el usuario envía sin aceptar, el agente recibe el texto original y la lista de recursos, y decide o pregunta.

Mensaje que recibe el agente:

```json
{
  "text": "Poné @madera-vieja en el casco",
  "references": [
    { "token": "@madera-vieja", "type": "texture", "id": "tex_01JG7K3M" }
  ],
  "selected_part_id": "part_01JG7M9Q"
}
```

## 6. Herramientas de la app

Se definen una sola vez y se ofrecen de dos formas: como funciones (tool calling) para las APIs y como servidor MCP para Claude Code u otros agentes con MCP.

| Herramienta | Entrada | Qué hace |
|---|---|---|
| `get_scene` | ninguna | Devuelve piezas con su nombre, alias, receta y materiales, cuáles están ocultas y la selección |
| `list_assets` | `query?`, `type?` | Busca texturas y mallas |
| `set_parts` | `parts[]` | Crea piezas nuevas o cambia la receta, el lugar o el material de las existentes. Solo recalcula esas y sus copias. Devuelve medidas, límites, avisos y qué piezas conviene revisar |
| `delete_part` | `part_id` | Borra una pieza |
| `assign_texture` | `part_id`, `texture_id`, `channel?`, `repeat?`, `rotation?` | Aplica una textura con todos sus mapas. Con `channel`, solo ese. `repeat` va de 0,25 a 12; 1 es el tamaño real |
| `set_material` | `part_id`, `color?`, `metallic?`, `roughness?` | Cambia el material. Responde solo el alias y el material, porque las medidas no cambian |
| `transform_part` | `part_id`, `position?`, `rotation?`, `scale?` | Mueve, gira o escala. `scale` es un solo número, en porcentaje. Un eje `null` conserva su valor exacto |
| `render_preview` | `view?` | Devuelve una imagen con 4 vistas: frente, derecha, atrás e izquierda, con la cámara un poco elevada. Con `view`, solo esa. Solo si el modelo acepta imágenes |

- En `transform_part`, `{ "part_id": "cofre", "position": [null, 2, null] }` lleva el cofre a Y = 2 m sin tocar X ni Z. En `rotation` funciona igual.
- **Comandos solo de la app:** renombrar, ocultar o mostrar, apoyar en el piso, restablecer, deshacer y rehacer. Pasan por la misma cola que las herramientas, pero en v0.1 no se ofrecen al agente.
- `channel`: `base_color`, `normal`, `roughness`, `metallic`.
- Una pieza nueva es gris claro satinada, salvo que `set_parts` traiga su `material`, con `color`, `metallic` y `roughness`. Una copia tampoco toma el de su original.
- **Lo que se le perdona al agente:** una referencia a una pieza se normaliza como los nombres, así que "empuñadura" encuentra `empunadura`; un `part_id` vale solo tal cual. También se aceptan llaves sobrantes al final y los argumentos envueltos en `arguments`, si lo demás es válido. Cualquier otra duda es un error.
- **Errores del motor:** llevan un código. La interfaz muestra con él un texto simple en el idioma elegido, con el detalle plegado; el agente recibe el detalle en inglés.
- Todo ID inexistente devuelve un error claro; nunca se ignora.
- Los pedidos que cambian el modelo esperan en cola y se aplican en el orden en que llegaron, porque algunos modelos mandan varias llamadas a la vez. Cada uno parte del resultado del anterior y devuelve su propia respuesta. Si uno falla, los siguientes se ejecutan igual.
- Un cálculo solo se descarta con una acción explícita: Cancelar, o abrir otro modelo. Corta el cálculo en curso y vacía la cola; esos pedidos devuelven un error que dice que se cancelaron.
- `set_parts` aplica todo o nada. Si falla, el modelo anterior sigue visible y el agente recibe el error para corregirlo. Después de 3 fallas seguidas, el pedido termina.

### Motor de geometría

Crate de Rust `meshaix-geometry`, sin dependencias de Tauri ni de la interfaz, para poder probarlo solo.

**Receta:** cada pieza se describe con JSON, no con un lenguaje nuevo. Así lo entiende cualquier modelo y se valida con un esquema antes de ejecutar.

```json
{
  "name": "Chest body",
  "shape": {
    "op": "subtract",
    "from": { "op": "box", "size": [0.8, 0.5, 0.4] },
    "tools": [
      { "op": "box", "size": [0.7, 0.4, 0.4], "position": [0, 0, 0.1] }
    ]
  }
}
```

Operaciones de v0.1:

| Grupo | Operaciones |
|---|---|
| Formas básicas | `box`, `sphere`, `cylinder`, `cone`, `torus` |
| Desde un perfil 2D | `extrude`, `revolve`, `loft`, `sweep` |
| Combinar | `union`, `subtract`, `intersect` |
| Repetir | `mirror`, `linear_array`, `radial_array`, `path_array` |
| Cualquier forma | `position`, `rotation`, `scale` |

Campos de cada operación:

| Operación | Campos |
|---|---|
| `box` | `size` `[x, y, z]`; opcionales: `wall`, `open` |
| `sphere` | `radius`; opcional: `segments` |
| `cylinder` | `radius`, `height`; opcionales: `axis`, `segments`, `wall`, `open` |
| `cone` | `radius`, `height`; opcionales: `top_radius` (0 por defecto), `axis`, `segments` |
| `torus` | `radius`, hasta el centro del tubo, y `tube_radius`, menor que `radius`; opcionales: `axis`, `segments` |
| `extrude` | `profile`, `height`; opcionales: `axis` y, si el perfil es un círculo, `segments` |
| `revolve` | `profile`, solo con puntos. Siempre da la vuelta completa; opcionales: `axis`, `segments` |
| `union`, `intersect` | `shapes`, dos o más |
| `subtract` | `from`, y `tools`, una o más |
| `mirror` | `shape`, `axis`. Conserva el original y le suma su reflejo |
| `linear_array` | `shape`, `count`, `step` `[x, y, z]` |
| `radial_array` | `shape`, `count`; opcional: `radius` |

Atajos, para que el modelo no tenga que calcular:

- `axis`: `"x"`, `"y"` o `"z"`; por defecto, `"z"`. Una rueda es un `cylinder` con `"axis": "x"`, sin girarlo. En `cone`, la punta mira hacia el lado positivo.
  - En `extrude`, `"y"` pone el perfil de pie mirando al frente, tal como se escribe: `x` va hacia la derecha e `y` hacia arriba. Con `"x"` se lee igual, mirando la pieza desde la derecha. Sirve para cerraduras, guardas y carteles.
  - En `revolve`, el segundo número del perfil avanza hacia el lado positivo del eje.
- `wall`: espesor de pared en metros. Hace el hueco solo. A lo ancho y a lo largo tiene que ser menor que la mitad. En un cilindro se mide sobre las caras planas, así un prisma de 4 lados tiene la misma pared que un `box`.
- `open`: qué extremo queda abierto: `"top"`, `"bottom"`, `"both"` o `"none"`. Solo va con `wall`; por defecto, `"top"`. En un cilindro, `"top"` es el lado positivo de su eje.
  - En la altura solo cuentan las paredes que existen: con `"both"` la altura no cuenta; con `"top"` o `"bottom"` tiene que ser mayor que `wall`; con `"none"`, mayor que dos veces `wall`.
  - Adentro quedan siempre 0,1 mm o más. Si `wall` no entra, el error dice qué medida no alcanza y el máximo para esa forma.
- `mirror`: refleja sobre el plano que pasa por el origen y es perpendicular a `axis`. Con `"x"`, lo que está a la derecha aparece también a la izquierda.
- `count`: cantidad total, contando el original, de 2 a 256. `step` es la distancia de una copia a la siguiente. `radial_array` reparte las copias en la vuelta completa.
- `radius` en `radial_array`: aleja la forma del centro, hacia X, antes de repetirla alrededor de Z. Las copias giran para mirar hacia afuera.
- `segments`: cuántos lados tiene una curva, de 3 a 128. Sirve para un estilo low poly y para prismas. Sin él, decide la app, entre 16 y 64 según el tamaño.
  - En `sphere` y `torus` son los lados de la vuelta completa; el otro sentido usa la mitad.
  - Con menos de 16 lados, la forma apoya una cara plana hacia el frente, y acostada con `axis` apoya una cara en el piso. Desde 16, si es múltiplo de 4, mide justo su diámetro.

`union`, `subtract` e `intersect` se anidan. En un error, el campo dice dónde está: `from.shapes[1].size[0]`. Si un corte o una intersección no deja nada, es un error.

`scale` es un número para los tres ejes o `[x, y, z]`, siempre positivo. Para reflejar se usa `mirror`.

Llegan en la etapa 1c. El orden, los riesgos y los errores de cada una están en `docs/stage-1c-plan.md`:

| Operación | Campos nuevos |
|---|---|
| `box`, `cylinder` | `edge_radius`, `edge_segments` |
| `extrude` | `smooth`, `edge_radius`, `edge_segments`, `top_scale`, `twist` |
| `revolve` | `smooth` |
| `sweep` | `profile`, `path`; opcionales: `smooth` y, si el perfil es un círculo, `segments` |
| `loft` | `sections`, dos o más; opcionales: `axis`, `smooth` y, si hay círculos, `segments` |
| `path_array` | `shape`, `path`, `count`; opcional: `smooth` |

```json
{ "op": "box", "size": [0.8, 0.5, 0.4], "edge_radius": 0.02 }
{ "op": "cylinder", "radius": 0.3, "height": 0.8, "edge_radius": 0.02 }
{ "op": "extrude", "profile": { "rectangle": [0.05, 0.05] }, "height": 0.7, "top_scale": 0.6, "twist": 90 }
{
  "op": "loft",
  "axis": "y",
  "sections": [
    { "at": 0, "point": [0, 0.3] },
    { "at": 0.5, "profile": [[-0.1, 0], [0.1, 0], [0.3, 0.3], [-0.3, 0.3]] },
    { "at": 2, "profile": [[-0.2, 0], [0.2, 0], [0.4, 0.3], [-0.4, 0.3]] }
  ]
}
{
  "op": "sweep",
  "profile": { "circle": 0.01 },
  "path": [[-0.1, 0, 0], [0, 0, 0.08], [0.1, 0, 0]],
  "smooth": true
}
{
  "op": "revolve",
  "profile": [[0, -0.5], [0.2, -0.5], [0.35, -0.15], [0.15, 0.25], [0.25, 0.5], [0, 0.5]],
  "smooth": true
}
{
  "op": "path_array",
  "shape": { "op": "sphere", "radius": 0.01 },
  "path": [[0, 0, 0], [0.2, 0, 0.1], [0.4, 0, 0]],
  "count": 8
}
```

- `edge_radius`: redondea todos los bordes. Es opcional; sin él, o con 0, quedan filosos. Si no entra, se usa el máximo posible y la respuesta avisa qué valor se usó; la receta conserva el que se escribió.
  - En `box`, como máximo la mitad del lado menor. En `cylinder`, como máximo el radio o la mitad de la altura, lo que sea menor. Si ese máximo es menor que 0,1 mm, los bordes quedan filosos y también se avisa.
  - En `extrude` redondea los bordes de las dos tapas y las esquinas que salen hacia afuera; las que entran quedan filosas. El máximo es la mitad de la altura o lo que permita el lugar más angosto del perfil. No va junto con `top_scale` ni `twist`.
  - Con `wall`, el hueco acompaña la curva para que la pared tenga el mismo espesor; si el radio no supera la pared, las esquinas de adentro quedan filosas. El borde de un extremo abierto también se redondea, por dentro y por fuera, hasta la mitad de la pared. En la altura tienen que entrar los bordes redondeados de los dos extremos. Si alguno de estos límites achica el radio, también se avisa.
  - Las caras planas conservan su normal y solo el borde se ve curvo, sin importar cuántos tramos tenga.
- `edge_segments`: en cuántos tramos se divide cada borde redondeado, de 1 a 8; por defecto, 2. Una caja con 2 tiene 92 triángulos. Solo va con `edge_radius`.
- `smooth` en `extrude` y `revolve`: pasa una curva por los puntos del perfil en vez de unirlos con rectas. Es opcional; sin él, rectas. Solo va con un perfil de puntos. Las esquinas que giran más de 65° siguen siendo esquinas, así que una base plana queda plana. Un hexágono regular gira 60° en cada punto, así que con `smooth` queda redondeado. Para conservarlo, no usar `smooth`, o usar un `cylinder` con 6 `segments`.
- `top_scale`: tamaño del extremo de arriba de un `extrude` comparado con el de abajo, de 0 a 10. Con 0 termina en punta. `twist`: cuánto gira de un extremo al otro, en grados, hasta diez vueltas. Con un valor positivo, el extremo de arriba gira en sentido antihorario visto desde arriba. Los dos usan el centro de la caja del perfil. Con `axis`, "arriba" es el lado positivo de ese eje.
- `loft`: une dos o más secciones a lo largo de `axis`, que por defecto es `"z"`. `at` es la posición de cada una, siempre creciente. Cada `profile` se lee como en `extrude` con ese `axis`. Una sección puede ser una lista de puntos, un círculo o un rectángulo, y se pueden mezclar: el motor iguala la cantidad de puntos de los círculos y los rectángulos. Las listas tienen la misma cantidad de puntos, en el mismo orden; si no coinciden, el error dice cuántos tiene cada una. La primera y la última pueden ser un `point` `[x, y]`, para terminar en punta. Si no, los extremos quedan cerrados. Con `smooth`, una curva pasa por las secciones y también por los puntos de cada perfil, con la misma regla de las esquinas.
- `sweep`: lleva el perfil por el camino, siempre perpendicular a él. Con solo dos puntos sirve de barra o soga de A a B, sin calcular ángulos; la guía del agente lo explica cuando llegue. Con `smooth`, el camino es una curva que pasa por los puntos; sin él, tramos rectos. Los extremos quedan cerrados. El camino no puede volver a su comienzo.
  - Mirando hacia donde avanza el camino, el primer número del perfil va a la derecha y el segundo hacia arriba. Si empieza vertical, el primero va a la derecha del modelo.
- `path`: dos o más puntos `[x, y, z]`, a 0,1 mm o más entre seguidos.
- `path_array`: reparte `count` copias a la misma distancia a lo largo del camino, desde el primer punto hasta el último. Las copias giran con él: la forma se escribe como para un camino que va hacia la derecha.
- `profile`: lista de puntos `[x, y]` de un contorno cerrado que no se cruza, en cualquier sentido. En `extrude`, `loft` y `sweep` también puede ser `{ "circle": radio }` o `{ "rectangle": [ancho, alto] }`, los dos centrados.
  - Se puede repetir el primer punto al final. Los puntos seguidos van a 0,1 mm o más.
  - En `revolve`, el primer número es la distancia al eje: 0 o desde 0,1 mm.
- Si una forma se cruza o se apoya sobre sí misma, por ejemplo en una curva muy cerrada, se rechaza con un error. Nunca se acepta en silencio.

**Geometría binaria:** el motor entrega al visor los datos en binario (posiciones, normales, UV e índices), no en JSON. Usar la respuesta binaria de Tauri y cargarla directo en `BufferGeometry`.

```
header:    magic "MAIX", format version, vertex count, index count
positions: f32 x 3 per vertex
normals:   f32 x 3 per vertex
uvs:       f32 x 2 per vertex
indices:   u32
```

- Little-endian y bloques alineados a 4 bytes.
- Una pieza por mensaje: cambiar la tapa no reenvía todo el cofre.
- Es un formato interno, para el visor y la caché. Para compartir se exporta GLB.

**Convenciones**

- `rotation`: `[x, y, z]` en grados, equivalente a `THREE.Euler` con orden `XYZ`. Las pruebas comparan el resultado de Rust con el de Three.js.
- Orden de aplicación: escala, rotación, posición.
- `box`, `sphere`, `cylinder`, `cone` y `torus`: centro de su caja envolvente en el origen. El eje de `cylinder`, `cone` y `torus` es Z.
- `extrude`: perfil en el plano XY, tal como se escribe; la altura va sobre Z, centrada en `z = 0`. Con `axis`, la altura va sobre ese eje, también centrada.
- `revolve`: perfil en el plano XZ con `x >= 0`, girado alrededor de Z o del eje que diga `axis`.
- `loft` y `sweep`: quedan en las coordenadas escritas, sin centrar.
- El frente de un modelo mira hacia `-Y`. Al exportar queda en `+Z`, el frente de glTF.
- El visor convierte de Z hacia arriba a Y hacia arriba en un único nodo raíz.

**Reglas del motor**

- Unidades en metros y eje Z hacia arriba. Convertir a Y hacia arriba al exportar GLB.
- La misma receta da siempre el mismo resultado, también entre sistemas operativos. Las funciones trigonométricas usan `libm`, en Rust puro, y el CI compara las mallas de `examples/` en Fedora, Ubuntu y Windows.
- Las curvas se ven lisas desde 16 lados; con menos, se ve cada cara, al estilo low poly. En un perfil, un vértice es liso si gira tan poco como un círculo de 16 lados (22,5°). Tapas, esquinas y bordes de cortes quedan filosos. Los bordes de `edge_radius` siempre se ven lisos.
- Las formas que se tocan se unen sin dejar paredes adentro, también con medidas decimales como 0,1 y 0,3.
- El motor corre fuera del hilo de la interfaz: el visor sigue respondiendo mientras calcula.
- `manifold-rust` queda detrás de una interfaz propia (`BooleanBackend`), para poder cambiarlo.
- Rechazar medidas nulas, negativas o no numéricas, y campos desconocidos. Cada error dice qué campo falla, qué valor llegó y un ejemplo correcto.
- Medidas de 0,0001 a 10.000 m, y `scale` de 0,001 a 1.000.
- Límites por pieza, para que una receta mala no cuelgue la app:

| Límite | Valor |
|---|---|
| Triángulos | 50.000 |
| Formas, contando repeticiones | 256 |
| Niveles anidados | 16 |
| Puntos por perfil, por camino y secciones de un `loft` | 256 |
| Tiempo | 5 s |

- Los triángulos se cuentan en el resultado y también antes de combinar formas, sumando todas las copias. Las formas y los niveles se cuentan antes de empezar.
- Al llegar al límite de tiempo se corta la operación en curso y la app sigue funcionando.
- Cada error dice qué límite se pasó, cuánto llegó y cómo achicarlo.

El tiempo es la última red, porque depende de la PC. La guía del agente pide muchos menos triángulos: 100.000 es la meta para todo el modelo.

- No copiar código de Sculta.

### Piezas

Las piezas, sus nombres y sus relaciones viven en `meshaix-scene`, otro crate sin dependencias de Tauri ni de la interfaz. Usa `meshaix-geometry` para construir cada forma.

- El `part_id` lo crea la app y no cambia al modificar la receta.
- Todo campo `part_id` acepta el ID o el alias. La app lo resuelve y guarda siempre el ID.
- Cada pieza tiene un nombre visible ("Casco"), que es el único campo que edita el usuario. La app genera el alias a partir de él, en minúsculas, sin tildes y con guiones: `casco`. Si el usuario elige un nombre cuyo alias ya existe, la app agrega un número: `casco-2`.
- Las letras de otros alfabetos se conservan: "Меч" da `меч`. Un nombre sin ninguna letra ni número es un error.
- Al cambiar el nombre cambia el alias. El `part_id` no cambia nunca.
- El alias es único en el proyecto. Los alias no pueden empezar con `part_`, para no confundirse con un ID, ni ser `ground`, que es el piso.
- En `set_parts`, cada pieza lleva `part_id` o `name`: `part_id` modifica una pieza existente y `name` solo crea. Al crear hace falta `shape` o `same_as`, uno de los dos. Al modificar puede ir cualquiera de ellos, `place`, `material` o varias de esas cosas; lo que no se envía queda como estaba.
- Si ya existe una pieza con el alias de un `name`, o dos piezas nuevas de la misma lista generan el mismo, `set_parts` devuelve un error y no aplica nada. El error dice qué alias está ocupado, el `part_id` de la pieza que lo usa (si ya existe) y cómo seguir: usar `part_id` para modificarla u otro `name` para crear.
- La app nunca agrega un número al alias de una pieza que crea el agente, así que el agente lo sabe de antemano.
- Las acciones se ejecutan en orden, así que una acción puede usar el alias de una pieza creada antes en la misma lista. Esto permite crear y pintar en un solo mensaje en modo básico.
- Al borrar una pieza, su textura sigue en la biblioteca.
- Las transformaciones manuales se guardan aparte de la receta y no se pierden al regenerar.
- La escala de una pieza es uniforme en v0.1, de 1 a 10000 %. No afecta al `scale` de las recetas, que es parte de la forma.
- Ocultar una pieza no la borra. El estado se guarda en el proyecto.

### Copias de una pieza

Con `same_as`, una pieza usa la receta de otra en lugar de escribirla de nuevo. Tiene su propio nombre, `part_id` y `place`:

```json
{ "name": "Pata 2", "same_as": "pata-1", "place": { "on": "ground" } }
{ "name": "Manija derecha", "same_as": "manija-izquierda", "mirror": "x" }
```

- `same_as` acepta un ID o un alias, también de una pieza de la misma lista, en cualquier orden. No puede ir junto con `shape`.
- `mirror` refleja la copia: `"x"`, `"y"`, `"z"` o una lista, como `["x", "y"]`. Solo va con `same_as`. Refleja sobre el origen de la receta y no suma el original, a diferencia de la operación `mirror`. Al repetir `same_as` sin `mirror`, la copia deja de estar reflejada.
- Si cambia la receta de la original, cambian todas las copias. Mover, girar o escalar la original no las afecta.
- Una copia puede tener copias. Si es una cadena circular, el error muestra el recorrido.
- Si a una copia se le manda un `shape`, deja de ser copia.
- Si se borra la original, las copias conservan la receta y cómo se ven. La primera pasa a ser la original de las demás y, si estaba reflejada, sigue así aunque cambie su receta.
- La malla se calcula y se envía una sola vez. El visor y la exportación reflejan esa misma malla y dan vuelta su textura, para que no se lea espejada. La costura de la textura también se refleja: con `"y"` queda adelante.

### Ubicación relativa

Cada pieza puede llevar `place`, que la ubica respecto de otra. Así el agente no calcula coordenadas.

```json
"place": { "on": "cofre", "align": { "x": "center", "y": "min" }, "offset": [0, 0, 0] }
"place": { "to": "tapa", "align": { "x": "center", "y": "before", "z": "max" } }
```

| Campo | Qué hace |
|---|---|
| `on` | Apoya la pieza sobre otra. Si `align` no dice otra cosa, la centra en X e Y |
| `to` | Toma otra pieza como referencia, sin apoyarla. Un eje que no está en `align` vale `center` |
| `align` | Por eje: `min`, `center` o `max` igualan ese lado o el centro; `before` y `after` la pegan por fuera, del lado menor o mayor |
| `offset` | Corrimiento en metros después de ubicar, por ejemplo para meter hacia adentro las patas de una mesa. Opcional |

- Lleva `on` o `to`, nunca los dos. Con `on` no se puede alinear Z.
- La referencia es un ID, un alias o `ground`, el piso en `z = 0`. Respecto del piso, X e Y se alinean con el origen. Puede ser una pieza de la misma lista, en cualquier orden.
- La relación queda guardada por `part_id`, así que renombrar no la rompe.
- **Cálculo:** usa los límites de cada receta, es decir, la caja recta que contiene la forma, sin las transformaciones de `transform_part` ni del inspector. Una rotación dentro de la receta es parte de la forma: cambia sus límites, pero no gira a las demás.
- **Si cambia la receta de la base:** la app vuelve a ubicar las piezas que dependen de ella, en el mismo paso de deshacer. Solo cambia su posición, no su forma.
- **Grupo:** las piezas con `place` siguen a su base. Al mover, girar o escalar la base con `transform_part` o el inspector, la transformación se aplica a todo el grupo, incluidas las piezas que dependen de otras del grupo. El piso no forma grupo.
- Transformar una pieza que depende de otra no mueve a su base. Ese ajuste se suma a `place` y se conserva al volver a ubicar.
- Si `set_parts` trae un `place` distinto, la pieza se ubica de nuevo sin contar cuánto se había movido a mano. Si trae el mismo `place`, no cambia nada.
- Si una pieza que ya existe entra a un grupo, sale o cambia de base, conserva el tamaño y el giro con que se ve. La app ajusta sus valores propios para compensar: una que salió de una base al 150 % y vuelve queda en 100 %, como al principio. Una pieza nueva toma el tamaño y el giro del grupo.
- En el inspector y en `transform_part`, la posición es la final en el modelo; el giro y la escala son los propios de la pieza, sin contar los de su base.
- `"place": null` quita la relación y deja la pieza donde estaba, con el mismo giro y tamaño. Lo mismo pasa si se borra la base.
- Una referencia inexistente o circular devuelve un error y no se aplica nada. Si no existe, el error lista los alias disponibles; si es circular, muestra el recorrido.

### Escala y giro de una pieza

Al escalar con `transform_part` o el inspector, un punto queda fijo en el modelo, aunque la pieza esté girada:

- **Base de un grupo**, sin `place` o ubicada respecto de `ground`: el centro de la base de todo el grupo. Así sigue apoyada en el piso.
- **Pieza ubicada respecto de otra:** su punto de contacto, según cada eje de `align`:

| Ubicación | Qué queda fijo |
|---|---|
| `on` | La cara de abajo; en X e Y, lo que diga `align` o el centro |
| `before`, `after` | La cara que toca a la otra pieza |
| `min`, `max` | Ese lado |
| `center`, o un eje sin `align` | El centro |

El giro usa siempre el origen de la receta. Si un mismo pedido trae `position` y `scale`, vale esa posición.

**Apoyar en el piso** es un botón del inspector para cuando algo queda hundido o en el aire. Sube o baja el grupo entero hasta que su punto más bajo toca `z = 0`. El grupo es el de la primera base: con la tapa seleccionada baja el cofre completo, no solo la tapa. Es un paso de deshacer.

**Restablecer** quita lo que se movió, giró o escaló a mano, y deja la pieza como dicen su receta y su `place`.

### Respuesta de `set_parts`

Incluye las piezas enviadas, sus copias y las que se movieron por depender de ellas:

```json
{
  "parts": [
    {
      "part_id": "part_01JG7M9Q",
      "alias": "cofre",
      "size": [0.8, 0.5, 0.4],
      "bounds": { "min": [-0.4, -0.25, 0], "max": [0.4, 0.25, 0.4] }
    }
  ],
  "followers": [
    { "part_id": "part_01JG7MB2", "alias": "tapa", "follows": "cofre", "size": [0.84, 0.54, 0.1] }
  ],
  "model": {
    "size": [0.84, 0.54, 0.55],
    "bounds": { "min": [-0.42, -0.27, 0], "max": [0.42, 0.27, 0.55] }
  },
  "warnings": [
    {
      "type": "floating",
      "part_ids": ["part_01JG7MB2"],
      "message": "'tapa' does not touch any other part. It follows 'cofre', 0.05 m down (-Z). To fix it, move 'tapa' 0.05 m down (-Z), for example with \"place\": { \"on\": \"cofre\" }"
    }
  ],
  "warnings_left_out": 0
}
```

- Para el visor, cada pieza lleva además su nombre, su material, si está visible, su posición, giro y escala en el modelo, cómo se refleja, y qué malla usa y si cambió. Una malla se envía una sola vez, aunque la usen varias piezas, y solo si no está ya en el visor.
- Para el inspector, cada pieza lleva su giro y su escala propios, a qué pieza sigue y si se movió, giró o escaló a mano.
- También para el visor, `order` lista los IDs de todas las piezas del modelo. Una que no está ahí se borró.
- `followers`: cuando una pieza cambia de tamaño, lista las que la siguen, directamente o a través de otras, y conservaron el suyo. Trae sus medidas y a quién siguen, para que el agente revise si las ajusta. No incluye las que ya venían en el pedido ni las copias que cambiaron con su original. Con `transform_part` queda vacía, porque el grupo se escala entero.
- Medidas y límites en metros, con todas las transformaciones aplicadas. `parts` trae los de cada pieza que cambió o se movió, y `model` los del modelo entero.
- `floating`: una pieza o un grupo de piezas no tiene contacto con el resto del modelo. El piso no cuenta: una espada sola no flota. Se consideran en contacto hasta 1 mm de separación, o el 1 % de la medida más grande del modelo si es menos. El aviso mide hasta la pieza a la que sigue o, si no sigue a ninguna, hasta la más cercana.
- `overlap`: una pieza queda casi toda dentro de otra. Avisa desde el 90 % de su volumen e informa el porcentaje y la salida más corta. Superponerse un poco es normal, como una hoja dentro del mango, y no avisa.
- Cada aviso dice cuánto hay que mover la pieza y hacia dónde, y sugiere un `place` listo para enviar. Si el `place` ya es correcto pero la pieza se movió a mano, sugiere la `position` para `transform_part`.
- Los avisos miran todo el modelo y no bloquean. Si la revisión pasa de 1 s, el cambio se aplica igual y un aviso `incomplete` dice que quedó sin terminar.
- Van hasta 10 avisos por respuesta: primero los de las piezas del pedido, después los de las que se movieron con ellas y al final los demás. `warnings_left_out` dice cuántos quedaron afuera. Si hay un aviso `incomplete`, va antes que todos.
- Varias piezas que se tocan entre sí y flotan juntas dan un solo aviso, con todos sus `part_ids`.
- `adjusted`, en la etapa 1c: un `edge_radius` no entraba y se usó otro valor. Dice la pieza, el campo, el valor pedido y el usado. Solo va en la respuesta del `set_parts` que envió esa receta, y no pide corregir nada.
- Los demás comandos responden lo mismo, también deshacer y rehacer.

### Ejemplo completo: cofre con tapa

```json
{
  "parts": [
    {
      "name": "Cofre",
      "shape": {
        "op": "subtract",
        "from": { "op": "box", "size": [0.8, 0.5, 0.4], "edge_radius": 0.02 },
        "tools": [
          { "op": "box", "size": [0.7, 0.4, 0.4], "position": [0, 0, 0.1] }
        ]
      },
      "place": { "on": "ground" }
    },
    {
      "name": "Tapa",
      "shape": { "op": "box", "size": [0.84, 0.54, 0.1], "edge_radius": 0.02 },
      "place": { "on": "cofre" }
    },
    {
      "name": "Cierre",
      "shape": { "op": "box", "size": [0.08, 0.02, 0.12] },
      "place": { "to": "tapa", "align": { "x": "center", "y": "before", "z": "max" } }
    }
  ]
}
```

El cofre ocupa de 0 a 0,4 m de alto, la tapa de 0,4 a 0,5 y el cierre cuelga por delante, de 0,38 a 0,5. Antes de la etapa 1c, el mismo ejemplo funciona sin `edge_radius`.

Si después el cofre pasa a medir 0,6 m de alto, el agente envía solo la receta nueva del cofre. La tapa sube sola, de 0,6 a 0,7 m, y el cierre la sigue. Si en cambio cambia el ancho, la tapa se vuelve a centrar pero conserva su medida: la respuesta la lista en `followers` y el agente tiene que agrandarla.

Si el usuario gira o agranda el cofre en el inspector, la tapa y el cierre giran o se agrandan con él.

### Segundo ejemplo: mesa de cuatro patas

Las patas 2, 3 y 4 son copias de la primera:

```json
{
  "parts": [
    {
      "name": "Tablero",
      "shape": { "op": "box", "size": [1.2, 0.7, 0.04] },
      "place": { "on": "ground", "offset": [0, 0, 0.7] }
    },
    {
      "name": "Pata 1",
      "shape": { "op": "box", "size": [0.05, 0.05, 0.7] },
      "place": { "to": "tablero", "align": { "x": "min", "y": "min", "z": "before" }, "offset": [0.05, 0.05, 0] }
    },
    {
      "name": "Pata 2",
      "same_as": "pata-1",
      "place": { "to": "tablero", "align": { "x": "max", "y": "min", "z": "before" }, "offset": [-0.05, 0.05, 0] }
    },
    {
      "name": "Pata 3",
      "same_as": "pata-1",
      "place": { "to": "tablero", "align": { "x": "min", "y": "max", "z": "before" }, "offset": [0.05, -0.05, 0] }
    },
    {
      "name": "Pata 4",
      "same_as": "pata-1",
      "place": { "to": "tablero", "align": { "x": "max", "y": "max", "z": "before" }, "offset": [-0.05, -0.05, 0] }
    }
  ]
}
```

El tablero es la base: queda de 0,7 a 0,74 m de alto y cada pata va debajo, de 0 a 0,7 m, a 5 cm de los bordes.

Si el tablero pasa de 1,2 a 1,6 m de ancho, el agente envía solo la receta nueva del tablero:

```json
{ "parts": [{ "part_id": "tablero", "shape": { "op": "box", "size": [1.6, 0.7, 0.04] } }] }
```

| Pieza | X antes | X después |
|---|---|---|
| Tablero | de -0,6 a 0,6 | de -0,8 a 0,8 |
| Patas 1 y 3 | de -0,55 a -0,5 | de -0,75 a -0,7 |
| Patas 2 y 4 | de 0,5 a 0,55 | de 0,7 a 0,75 |

Las patas se corren 20 cm hacia afuera, siguen a 5 cm de los bordes y conservan su grosor. En cambio, escalar el tablero en el inspector agranda la mesa entera, con las patas incluidas.

Si el usuario agranda solo la pata 1 al 150 %, quedan fijos los lados `min` en X e Y y la cara de arriba, que toca el tablero:

| Pata 1 | X | Y | Z |
|---|---|---|---|
| Al 100 % | de -0,55 a -0,5 | de -0,3 a -0,25 | de 0 a 0,7 |
| Al 150 % | de -0,55 a -0,475 | de -0,3 a -0,225 | de -0,35 a 0,7 |

La pata crece hacia abajo y no atraviesa el tablero, pero queda 35 cm bajo el piso. **Apoyar en el piso** sube la mesa entera 35 cm: la pata 1 toca el piso y las otras tres quedan en el aire, todavía unidas al tablero.

### Deshacer y cancelar

- Un pedido al agente es un solo paso de deshacer, sin importar cuántas herramientas use.
- Cada cambio manual es un paso. Arrastrar un control cuenta como uno, al soltarlo. Ocultar o mostrar una pieza también es un paso.
- Al empezar un pedido, la app guarda el estado. Cancelar vuelve exactamente a ese punto.
- Si el pedido termina con error, se conserva lo que se aplicó bien y se avisa. El usuario puede deshacerlo en un paso.
- Mientras el agente trabaja, no se puede cambiar el modelo: ni con el inspector, ni con los controles del visor, ocultar, eliminar, deshacer o los atajos. Rust también rechaza esos cambios. Tampoco abrir otro modelo. Si el usuario abre otro proyecto, crea uno nuevo o cierra la ventana, la app pregunta si quiere cancelar el pedido. Se puede mover la cámara y seleccionar piezas. Un aviso corto explica el bloqueo. Lo que el usuario estaba arrastrando o escribiendo sin confirmar se descarta, como con Escape.
- El proyecto se guarda una vez, al terminar el pedido, y no después de cada herramienta.
- Un pedido que falla, se cancela o no cambia nada no agrega un paso, ni borra lo que se podía rehacer.
- Deshacer una eliminación devuelve la pieza con su ID, su material y su lugar en el grupo, y las que la seguían la vuelven a seguir.
- Deshacer y rehacer no mueven la cámara. La selección se conserva si la pieza todavía existe.
- El historial guarda hasta 100 pasos y 256 MB, y se vacía al abrir otro proyecto. Siempre se puede deshacer al menos el último paso, aunque pase ese tamaño.
- Atajos: `Ctrl+Z` deshace, `Ctrl+Shift+Z` rehace, `Ctrl+S` guarda, `Ctrl+O` abre y `Supr` elimina la pieza seleccionada. En macOS, con `Cmd`. `W`, `E` y `R` eligen mover, girar o escalar con los controles de la pieza.
- Mientras se escribe en un campo, solo actúan `Ctrl+S` y `Ctrl+O`; `Ctrl+Z`, `Supr` y las letras son del campo. En el chat, recién enviado un mensaje y sin nada nuevo escrito, `Ctrl+Z` deshace el pedido. Antes de guardar o abrir se confirma lo escrito. Si no es válido, se guarda el resto y el campo sigue mostrando su aviso.

## 7. Proveedores de IA

| Adaptador | Qué cubre | Quién maneja el ciclo del agente |
|---|---|---|
| `openai_compatible` | DeepSeek, OpenAI, OpenRouter, Ollama, LM Studio, llama.cpp y cualquier servidor con ese formato | La app |
| `anthropic` | API de Claude | La app |
| `claude_code` | Claude Code instalado por el usuario | Claude Code, por MCP |

Orden: primero `openai_compatible`, porque con un solo adaptador cubre la mayoría.

### Configuración

El usuario completa nombre, URL base, API key (opcional en modelos locales) y modelo. Incluir plantillas con la URL ya cargada y un campo libre para cualquier otra.

El botón **Probar conexión** verifica, en este orden:

1. Que el servidor responde y la clave es válida.
2. Que el modelo sabe usar herramientas, con una llamada de prueba.
3. Si acepta imágenes.

Resultado en lenguaje simple: "Funciona completo", "Funciona en modo básico" o "No funciona", con el motivo. Hasta la etapa 2b no hay modo básico, así que un modelo sin herramientas da "No funciona".

### Ciclo del agente para APIs

1. Enviar instrucciones, estado resumido de la escena, mensaje y herramientas.
2. Si el modelo pide una herramienta, validar los argumentos, ejecutarla y devolver el resultado.
3. Repetir hasta que responda sin pedir herramientas. Máximo 20 pasos y 200.000 tokens por pedido, configurables. Al llegar a un límite, el pedido termina y lo informa.

### Modo básico

Para modelos que solo chatean, sin herramientas: el modelo responde con un bloque JSON que contiene una lista de acciones con los mismos nombres y campos de la sección 6. La app lo valida y lo ejecuta. Si es inválido, le devuelve el error y reintenta hasta 3 veces.

### Reglas

- Guardar las API keys en el llavero del sistema operativo. Nunca en `project.json`, en registros ni en el repositorio.
- Las llamadas salen desde Rust, no desde la interfaz.
- Si la app se cierra por un fallo, deja un archivo con la causa en su carpeta de datos, sin claves ni contenido del proyecto. Se conservan los 10 últimos.
- Avisar qué se envía al proveedor: mensajes, recetas, nombres de piezas y de texturas, y las vistas previas si el modelo acepta imágenes.
- Mostrar los tokens usados cuando el proveedor los informe.
- Incluir en las instrucciones una guía corta de las operaciones del motor, con dos o tres ejemplos completos.
- Cambiar de proveedor no cambia el proyecto.

### Claude Code (opcional)

```bash
claude -p "<mensaje>" \
  --output-format stream-json --verbose --include-partial-messages \
  --mcp-config <config-de-la-app.json> \
  --allowedTools "mcp__meshaix__*" \
  --permission-mode dontAsk \
  --append-system-prompt-file <instrucciones.md> \
  --resume <session_id>
```

- Omitir `--resume` en el primer mensaje; guardar el `session_id` que devuelve.
- Pasar los argumentos como lista, nunca armando un texto para la shell.
- Ejecutar en una carpeta vacía de la app, no en la carpeta del usuario.
- `--bare` no usa el login de suscripción: necesita API key. La documentación dice que será el modo por defecto de `-p`, así que probarlo con cada versión.
- Si Claude Code no está instalado o no tiene sesión, mostrar una pantalla que explique cómo resolverlo.
- Mostrar botón de cancelar, con el comportamiento definido en la sección 6.
- Antes de publicar este adaptador, revisar los términos vigentes de Anthropic para apps de terceros.

## 8. Interfaz

El aspecto y el comportamiento en pantalla están en [`docs/design/README.md`](docs/design/README.md). Toda tarea de interfaz sigue ese documento. Si contradice esta especificación, parar y preguntar.

- **Izquierda:** piezas arriba y biblioteca abajo, con pestañas Texturas y Mallas, miniatura y alias. Botón Importar, o arrastrar y soltar.
- **Centro:** visor, con luz de entorno, reflejos y sombras suaves. Girar la vista, desplazarla, acercar, tocar una pieza para seleccionarla, moverla con el mouse, arrastrar una textura sobre una pieza.
- **Derecha:** inspector de la pieza (nombre, posición, rotación, escala, color, metal, rugosidad, texturas, repetición).
- **Abajo:** chat, con el progreso en palabras simples ("Armando el casco").

Además:

- **Menú del proyecto:** en el nombre del proyecto, con Ejemplos, Nuevo, Abrir, Abrir reciente, Guardar, Guardar como e idioma. Al lado del nombre se ve si está guardado, guardando o si falló.
- **Ventana:** sin la barra del sistema. El encabezado la reemplaza: se arrastra desde sus zonas vacías, y doble clic maximiza o restaura. A la derecha van minimizar, maximizar o restaurar y cerrar; en macOS se usan los botones nativos. La ventana se achica desde los bordes y se acomoda a los costados. Si la página no carga, vuelve la barra del sistema, para poder cerrarla.
- **Vista:** arrastrar la gira y arrastrar con el botón derecho la desplaza. La ruedita acerca hacia donde está el cursor. Hay botones para acercar, alejar y centrar. El giro automático empieza apagado, con un botón para prenderlo y frenarlo.
- **Controles en la pieza:** la pieza elegida muestra controles para moverla, girarla y escalarla con el mouse, con X, Y y Z en los colores del diseño. La escala es uniforme. Actúan sobre todo el grupo, se ve en vivo y cada arrastre es un solo paso de deshacer. Con Ctrl, se ajustan de a 5 cm, 15° y 10 %. Escape cancela el arrastre. Usan los mismos comandos que el inspector.
- **Encuadre:** al abrir un modelo o tocar "Centrar la vista", la cámara lo encuadra entero, sea una espada o una casa, con margen y sin que lo tapen los paneles. Editar una pieza no mueve la cámara. Lo que el agente arma en un proyecto vacío queda encuadrado, hasta que el usuario mueve la vista.
- **Luz:** neutra, como de estudio de fotos. Los colores del modelo se ven fieles y no cambian con el tema, que solo cambia el fondo. Los metales reflejan paneles de luz, y en las caras planas se ve un degradado que cambia al girar la vista. La cuadrícula del piso se desvanece con la distancia. Hay sombra suave donde el modelo toca el piso y sombras de unas partes sobre otras.
- **Temas:** claro y oscuro. La primera vez usa el del sistema; después recuerda el que elija el usuario.
- **Ocultar pieza:** deja de verse en el visor sin borrarse, y la lista de piezas lo indica. No se exporta, salvo que el usuario lo pida.
- **Eliminar pieza:** sin pedir confirmación, porque se puede deshacer.
- **Acabados rápidos:** mate, satinado, pulido y metal. Cada uno fija los valores de metal y rugosidad.
- **Apoyar en el piso:** botón en Tamaño y posición. Sube o baja el grupo entero hasta tocar el piso (sección 6).
- **Ayuda del inspector:** un botón `?` muestra una explicación corta de cada sección abierta y recuerda la elección.

Tiempo real significa:

- Cambios del inspector y texturas: se ven al instante, sin pasar por el agente.
- Cambios de forma: se ven cada vez que termina un `set_parts`. Desde la etapa 2, las piezas aparecen de a una mientras el modelo escribe (sección 12). Pedir al agente que construya por etapas para que el modelo vaya apareciendo.

**Meta de rendimiento:** al menos 50 FPS con 100.000 triángulos a 1280x800.

**Resolución adaptable:** si al mover la vista o una pieza los cuadros se vuelven lentos, el visor baja la resolución de a poco, y al parar vuelve a la completa. En una máquina que cumple la meta no se activa.

**Referencia:** menos de 200 ms desde que se pide a Rust una malla de 100.000 triángulos hasta su primer cuadro. Se mide, pero no bloquea.

### Idiomas

- Inglés y español neutro, sin voseo. La primera vez usa el idioma del sistema; si no es ninguno de los dos, inglés. Se cambia desde el menú, sin reiniciar, y se recuerda.
- Todo lo que ve el usuario está en los dos: menús, ayuda, avisos, errores y diálogos. Los textos van en archivos aparte, y una prueba falla si falta alguno.
- Los errores se muestran en lenguaje simple, con el detalle técnico plegado.
- Los ejemplos se abren con los nombres de sus piezas en el idioma elegido: Cofre o Chest. Al cambiar de idioma, un ejemplo abierto que no fue modificado también cambia su nombre y los de sus piezas. Si el usuario ya lo editó o lo guardó, no se renombra nada; tampoco si deshizo todo pero todavía puede rehacer.
- En español, los números llevan coma decimal. Los campos aceptan coma y punto.

## 9. Texturas y UV

El motor genera las UV junto con la forma. En v0.1:

- Las UV van en metros: una unidad de UV es 1 m de superficie. Cada textura declara cuántos metros cubre, así que con repetición 1x se ve en su tamaño real en todas las piezas. Si es importada y no se sabe, 1 m. Sirve para madera, piedra, metal y otros patrones repetidos.
- **Caras planas:** la textura se apoya sin deformarse, derecha y legible desde afuera.
- **Cilindros, conos, `revolve` y costados de `extrude`:** la textura da la vuelta con una sola costura, atrás. Si el eje de la forma apunta hacia atrás, la costura queda abajo. En los bordes filosos de un `revolve` cada tramo sigue por su cuenta, y coinciden en el frente.
- **Superficies curvas en los dos sentidos** (`sphere`, `torus`, perfiles suaves de `revolve`, esquinas de `edge_radius`, `sweep` con curvas y `loft`): ninguna textura plana las cubre sin deformarse. El motor elige, para cada una, la forma de desenrollar con menos deformación.
- **Cortes y uniones:** no mueven ni estiran la textura del resto de la pieza. La superficie que deja un corte lleva la textura de la herramienta. En `mirror`, la copia no queda con la textura espejada.
- **Escala:** la textura conserva su tamaño real. El `scale` de una receta se cuenta al generar las UV. Al escalar una pieza o un grupo, la malla no cambia: el visor y la exportación multiplican las UV por la escala. Para agrandar la textura se usa `repeat`.
- Si la malla importada ya trae UV, se respetan.
- Dibujos que deben caer en un lugar exacto (una cara, un logo) quedan fuera de v0.1.
- Canales: color, relieve (mapa de normales), rugosidad y metal.
- La app incluye unas 12 texturas CC0 de 1K (1024x1024). El origen y la licencia de cada una se anotan en `THIRD_PARTY_NOTICES.md`. El instalador no crece más de 40 MB por ellas.

## 10. Importar y exportar

- Las mallas importadas se pueden mover, escalar y texturizar. **No** se puede cambiar su forma con el agente en v0.1.
- Preguntar la escala cuando el formato no trae unidades (STL, OBJ).
- **GLB:** recomendado para juegos. Texturas incluidas, metros, eje Y hacia arriba. El pivote del modelo queda en el centro de su base, apoyado en el piso. Cada pieza es un nodo que conserva el origen de su receta.
- **Nombres en el GLB:** se usa el nombre visible. Los signos que Godot no admite se reemplazan por `_`, y si dos nombres quedan iguales se numeran.
- **OBJ:** con `.mtl` y carpeta de texturas. Puede perder propiedades del material.
- **STL:** solo forma. Avisar que no lleva texturas ni color.
- Las piezas ocultas no se exportan por defecto. Exportar avisa cuántas hay y permite incluirlas.
- Validar archivos al importar: tipo real, tamaño máximo configurable, y sin acceso a rutas fuera del archivo elegido.

## 11. Formato del proyecto

El proyecto es un solo archivo `.meshaix`: un ZIP con esta estructura adentro. Así se copia, se manda y se guarda como cualquier documento.

```
mi-barco.meshaix
  project.json        # version, parts (ID, name, alias), visibility, materials, assignments, transforms
  model.json          # part recipes, copies and placement
  assets/textures/    # from stage 3
  assets/meshes/      # from stage 4
```

- **Se guarda lo necesario para rearmar el modelo**, no las mallas: abrirlo vuelve a construir las recetas y da exactamente el mismo modelo, con los mismos IDs. El historial de deshacer no se guarda.
- **Versión:** `project.json` lleva un número de versión desde el primer día. Todo lo nuevo que se agregue al formato usa otro número. Uno más nuevo que la app no se abre, y explica que hay que actualizarla. Los más viejos se abren siempre.
- **Escritura segura:** se escribe entero en un archivo temporal, en la misma carpeta, y después reemplaza al anterior en un solo paso. Un corte deja el proyecto anterior o el nuevo, nunca uno a medias.
- **El archivo puede venir de otra persona:** se lee en memoria y nunca se extrae al disco. Se rechaza si tiene adentro algo que no sea de la estructura, y todo lo que dice se controla como un pedido del agente. Si está dañado, el error lo explica y el modelo abierto no cambia.
- **Límites del modelo:** 2.000 piezas y 2.000.000 de triángulos contando las copias. Se aplican al crear o cambiar, con un error claro, así que todo modelo abierto se puede guardar.
- **Límites del archivo:** 64 MB en total y 16 MB cada texto. El total hay que revisarlo cuando lleguen las texturas.
- **Guardado automático:** después de cada cambio, si el proyecto ya tiene archivo. Si no tiene, o si no se pudo guardar, los cambios van a un borrador interno. Si la app se cierra de golpe o termina la sesión del sistema, al volver ofrece recuperarlo.
- **Nunca se pisa en silencio:** si otro programa borró o cambió el archivo, la app no lo toca, explica qué pasó y ofrece "Guardar como" o reemplazarlo. Lo mismo si el disco está lleno o no hay permiso: los cambios siguen abiertos y se puede reintentar.
- **Avisar solo si se pierde algo:** Nuevo, Abrir, un ejemplo y cerrar la ventana preguntan solo si hay cambios que no están en un archivo.

El formato completo está en `docs/architecture.md`, y el motivo del archivo único en `docs/decisions/0004-single-file-project.md`.

## 12. Etapas

Cada etapa termina cuando se cumple su criterio. Un control aparece recién en la etapa en que funciona. La 2 empezó antes que la 1c, para medir cuanto antes qué tan bien modela el agente. Con esas pruebas, la 1c se adelantó al resto de la 2, que sigue después.

**0. Prueba de riesgo.** Tauri + Three.js mostrando una malla creada en Rust y enviada en binario, más un corte hecho con Manifold.
Listo cuando: compila y gira con fluidez en Linux. Ahí, Tauri usa WebKitGTK y su WebGL puede rendir mal; si pasa, evaluar Electron antes de seguir. "Con fluidez" significa cumplir la meta de rendimiento de la sección 8.
Estado: criterios cumplidos en Linux y se sigue con Tauri. Windows se mide en la etapa 5. Ver `docs/stage-0-results.md` y `docs/decisions/0001-keep-tauri.md`.
Temporal: `src/benchmark/`, `src-tauri/src/benchmark.rs` y el canvas de tamaño fijo se usaron en las mediciones de esta etapa y se quitaron al terminar la etapa 1b.

**1. Motor de geometría.** Recetas, operaciones de v0.1, UV, validación y pruebas. Normales suaves en superficies curvas, conservando filosos los bordes de los cortes. UV con escala en metros. Ubicación relativa entre piezas. `set_parts`, todavía sin agente, con medidas, límites y avisos de piezas flotantes o superpuestas.
Listo cuando: un cofre, una mesa y una espada escritos a mano en JSON generan mallas cerradas y correctas; al cambiar el alto del cofre, la tapa queda apoyada; al ensanchar el tablero de la mesa, las patas siguen a la misma distancia de los bordes; al girar la base, gira todo el grupo; y una pieza separada o superpuesta a propósito genera su aviso sin bloquear.
Estado: criterios cumplidos. Ver `docs/stage-1-results.md`, con las medidas y lo que costó escribir en las recetas.

**1b. Visor e inspector, sin agente.** Cargar una receta fija, seleccionar piezas, cambiar color, deshacer.
Del diseño: temas, distribución de la pantalla, encabezado como barra de la ventana, con deshacer y rehacer, lista de piezas, visor con sus botones y los controles para mover, girar y escalar, e inspector sin texturas (con acabados rápidos, ocultar, eliminar, apoyar en el piso y ayuda).
Luz de entorno, reflejos y sombras suaves. El benchmark suma las mismas luces para medir la meta. Guardar y abrir el proyecto con el formato de la sección 11. Al terminar se quitaron `src/benchmark/`, `src-tauri/src/benchmark.rs`, el canvas de tamaño fijo y la cuadrícula numerada de prueba. La cuadrícula del piso queda, también en un proyecto vacío.
Al mirar desde abajo del piso, la cuadrícula no cruza por delante del modelo. Con el giro automático, la resolución se recupera sola cuando termina la carga.
Sin agente, el menú Ejemplos abre los modelos de `examples/`, con sus materiales. Que cada pieza conserve su `part_id` al cambiar la receta se comprueba con pruebas automáticas.
Listo cuando: cada pieza se selecciona por separado y conserva su `part_id` al cambiar la receta, un proyecto guardado se abre igual, y con luces y sombras se cumple la meta de rendimiento de la sección 8.

**2. Agente.** Adaptador `openai_compatible`, ciclo del agente, chat con respuesta en vivo, cancelar. Vista previa desde 4 lados.
Piezas en vivo: aparecen de a una mientras el modelo escribe, apenas la receta de cada una está completa. Son provisorias: entran al modelo solo cuando todo el `set_parts` es válido. Todo el pedido sigue siendo un solo paso de deshacer.
Del diseño: chat con progreso, tokens y errores en lenguaje simple, botón Cancelar y ventana para conectar el modelo, con el aviso de qué se envía. Hasta la 2b, esa ventana ofrece solo servidores compatibles con OpenAI y modelos locales. Los avisos del motor van en una línea simple debajo de la respuesta.
Listo cuando: con dos proveedores distintos, "hazme un cofre con tapa" produce un modelo, y "haz la tapa más alta" cambia solo la tapa.
Prueba de calidad: 10 pedidos fijos, en español neutro o en inglés, que no se cambian para poder comparar. Los resultados dicen qué idioma se usó. Con cada uno de los dos proveedores, al menos 8 de 10 terminan sin errores. Se corre a mano, porque usa claves y tiene costo; los resultados se guardan en `docs/`.

- "Hazme un cofre con tapa" / "Make me a chest with a lid"
- "Hazme una mesa de madera con cuatro patas" / "Make me a wooden table with four legs"
- "Hazme una espada medieval" / "Make me a medieval sword"
- "Hazme un barril con aros de metal" / "Make me a barrel with metal hoops"
- "Hazme un farol para colgar" / "Make me a hanging lantern"
- "Hazme un escudo redondo" / "Make me a round shield"
- "Hazme una campana dorada" / "Make me a golden bell"
- "Hazme una carreta de dos ruedas" / "Make me a cart with two wheels"
- "Hazme una casa pequeña con techo a dos aguas" / "Make me a small house with a gable roof"
- "Hazme un barco con una vela" / "Make me a boat with one sail"

"Sin errores" significa que el pedido termina, el modelo tiene piezas y ninguna flota. Los errores que el agente corrige solo se cuentan aparte. Como eso no dice si el modelo se parece a lo pedido, una persona le pone además una nota de 1 a 5.

Otros 3 pedidos cambian un modelo de ejemplo y se informan aparte:

- Sobre el cofre: "haz la tapa más alta" / "make the lid taller"
- Sobre la mesa: "ponle seis patas" / "give it six legs"
- Sobre la espada: "haz la guarda de hierro" / "make the guard out of iron"

Los ejemplos de las instrucciones del agente no pueden ser ninguno de estos objetos ni parecerse.

**1c. Más formas.** Bordes redondeados en `box`, `cylinder` y `extrude`, `loft` entre perfiles, `sweep` por un camino, perfiles curvos con `smooth` en `extrude` y `revolve`, `extrude` con afinado y torsión, y copias a lo largo de un camino. Antes, `build_geometry` se separa por familia de formas. Cada forma se suma a las herramientas y a la guía del agente en su misma tarea; al final se actualizan los ejemplos de la guía, se recorta y se mide. Ver `docs/stage-1c-plan.md`.
Listo cuando: el cofre con bordes redondeados, un casco de barco con `loft` y un asa con `sweep`, escritos a mano en JSON, generan mallas cerradas, sin sombras raras. Los mismos pedidos de antes, con el mismo modelo, se comparan con los resultados anteriores.

**2b. Más proveedores.** Modo básico, adaptadores `anthropic` y `claude_code`, servidor MCP.
Del diseño: opciones de API de Claude y Claude Code en la ventana de conexión.
Listo cuando: el mismo pedido funciona con cada adaptador sin cambiar el proyecto.

**3. Texturas e IDs.** Importar, alias, `@`, sugerencias. Canales de color, relieve, rugosidad y metal. Unas 12 texturas CC0 de 1K incluidas, con su origen y licencia anotados.
Del diseño: biblioteca con la pestaña Texturas, importar texturas, arrastrarlas sobre una pieza, controles de textura con giro, texturas avanzadas, `@` y sugerencias.
Veta: por defecto, la veta de la textura sigue el lado más largo de la pieza. Caso de prueba: la tapa de `treasure-chest`, donde hoy la textura sale girada 90° respecto del cuerpo.
Para decidir: comparar con texturas reales si en conos y baldes conviene que la textura no se incline hacia atrás.
Listo cuando: "esa madera en el casco" asigna la textura correcta, renombrar el alias no rompe la asignación, y el instalador no crece más de 40 MB por las texturas.

**4. Importar y exportar.** Mallas importadas y los tres formatos.
Del diseño: pestaña Mallas, importar mallas con el mismo botón y Exportar, con el aviso de piezas ocultas.
Listo cuando: el GLB abre en Godot y en Blender con texturas, escala, orientación, pivote y nombres correctos.

**5. Publicación.** Instaladores para Linux, Windows y macOS (compilados en CI; macOS se marca como experimental hasta que alguien lo pruebe en una Mac), README, licencia. Completar `THIRD_PARTY_NOTICES.md` con las librerías de toda la app.
Linux: AppImage, `.deb` y `.rpm`, compilados en la Ubuntu LTS más vieja que soporte Tauri (hoy 22.04), para que funcionen en más distros. Revisar esa versión antes de publicar, porque el soporte estándar de la 22.04 termina en 2027.
Windows: antes de publicar ahí, medir y cumplir la meta de rendimiento de la sección 8. La prueba se recupera del historial de Git.
Listo cuando: alguien sin conocimientos técnicos lo instala y hace su primer modelo sin ayuda.

**Después de la v0.1**

- **Editor de recetas:** al lado del visor, con cambios en vivo en los dos sentidos: editar el texto cambia el modelo, y cambiar el modelo actualiza el texto. Un texto inválido conserva la última figura y marca el error.
- **Parámetros del modelo, en la v0.2:** medidas con nombre, como "alto del cofre", que varias piezas comparten en sus recetas. El usuario las mueve con un control y todas las piezas que las usan se ajustan juntas, sin pasar por el agente.

## 13. Reglas para el código

Estas reglas se copian a `AGENTS.md` en la raíz del repositorio en la etapa 0, para que las lea cualquier agente. `CLAUDE.md` solo remite a ese archivo.

### Trabajo por partes

- Una etapa a la vez, dividida en tareas chicas. Una rama y un pull request por tarea.
- Cada tarea deja la app funcionando y con las pruebas en verde.
- No sumar funciones, dependencias ni abstracciones que la tarea actual no necesite.
- Al cerrar una etapa, parar, resumir lo hecho y esperar confirmación para la siguiente.

### Git

La rama principal es `master`. El agente crea las demás ramas. El dueño del proyecto hace los commits, las subidas, los pull requests y las uniones a `master`.

El agente, en cada tarea:

1. Comprueba que no haya cambios sin commit y que la tarea anterior ya esté en `master`. Si no, para y avisa.
2. Crea la rama desde `master`: `feat/part-selection`, `fix/glb-export`, `docs/providers`.
3. Hace los cambios y corre formato, análisis y pruebas.
4. Deja los cambios sin commit y para. Entrega: qué cambió, cómo probarlo y un mensaje de commit sugerido, en inglés y con Conventional Commits (`feat: add part selection`).
5. Espera a que el dueño confirme que ya lo unió antes de empezar la siguiente tarea.

El agente nunca ejecuta `git commit`, `git push`, `git merge`, `git rebase`, `git reset --hard` ni `gh pr`. Tampoco descarta cambios que no hizo.

Si una tarea conviene separarla en varios commits, indica qué archivos van en cada uno. Mantener `.gitignore` al día y avisar si aparece una clave, un `.env` o un archivo personal entre los cambios.

### Código

- Todo en inglés: nombres, comentarios, commits y documentación técnica.
- Cada función hace una sola cosa y su nombre lo dice. Si hace falta un comentario para explicar qué hace, primero mejorar el nombre o dividirla.
- Preferir retornos tempranos a condiciones anidadas.
- Tipos explícitos en los límites entre módulos. Sin `any` en TypeScript ni `unwrap()` de Rust fuera de las pruebas.
- Los errores se manejan o se devuelven con contexto; nunca se silencian.
- Sin código muerto, código comentado ni `TODO` sin un issue asociado.
- Formato y análisis automáticos en CI: Prettier, ESLint, `rustfmt` y Clippy.

### Comentarios

- En inglés, de una sola línea y solo cuando el motivo no se ve en el código.
- Explican por qué, no qué.
- Sin encabezados decorativos, separadores ni comentarios que repitan el código.

```ts
// Bad: loop through the parts and check if each one has a texture
// Good: STL has no units, so ask the user for the scale
```

### Documentación

La explicación larga va en archivos, no en comentarios:

- `README.md`: qué es, captura, instalación y primer modelo. En inglés, con versión en español.
- `docs/architecture.md`: módulos, flujo de datos y dónde va cada cosa.
- `docs/providers.md`: cómo conectar un modelo y cómo agregar un adaptador.
- `docs/decisions/`: una nota breve por decisión importante, con el motivo y lo descartado.
- `CONTRIBUTING.md`: cómo compilar, probar y enviar cambios.
- API pública de cada módulo: una línea de documentación por función exportada.

La documentación se actualiza en el mismo pull request que cambia el comportamiento.

### Pruebas y verificación

- Pruebas automáticas para: ciclo del agente con un proveedor simulado, operaciones del motor (incluido que `mirror` conserve la malla cerrada y con volumen positivo), mismas mallas en Fedora, Ubuntu y Windows, formato binario, detección de referencias, deshacer, guardar y abrir, exportar GLB.
- Verificar las opciones de Claude Code y la API de Manifold contra la versión instalada, y la de cada API contra su documentación. No de memoria.

## 14. Primer mensaje para el agente que programe la app

> Leé SPEC.md completo. Creá AGENTS.md con las reglas de la sección 13 y seguilas siempre. Vos solo creás las ramas; los commits, las subidas y los merges los hago yo. Implementá solo la etapa 0. Antes de escribir código, dividila en tareas chicas y decime qué versiones vas a usar y qué riesgos ves. Al terminar cada tarea, pará y pasame el mensaje de commit sugerido. Al terminar la etapa, mostrame cómo comprobar el criterio "Listo cuando" y esperá mi confirmación para seguir con la etapa 1.