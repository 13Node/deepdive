# Contribuir a Deepdive

Para informar de un fallo, incluye el sistema operativo, la versión, el panel que usas, los pasos para reproducirlo y el resultado esperado. Sustituye los datos reales por ejemplos. Para vulnerabilidades, sigue la [política de seguridad](SECURITY.md).

Mantén cada propuesta centrada en un cambio. Explica qué has probado y en qué plataformas. Si cambias la interfaz, comprueba los temas claro y oscuro, los textos largos y el tamaño del panel al desplegar los ajustes. Usa datos ficticios en las capturas.

## Antes de enviar una propuesta

- Ejecuta las [pruebas locales](README.md#desarrollo). Las pruebas automatizadas deben funcionar sin cuentas reales.
- Si cambias el protocolo, revisa el panel SwiftUI y el portátil. Conserva la confirmación explícita de las acciones y el control sobre las capturas.
- Si añades configuración, documenta las variables en `.env.example` sin valores privados. Mantén actualizado `engine/Cargo.lock` cuando cambien las dependencias.
- Incluye la atribución y la licencia de cualquier material de terceros que añadas.

Las contribuciones al proyecto se ofrecen bajo la [licencia GNU AGPLv3](LICENSE).
